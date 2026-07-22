/**
 * 思维导图格式转换工具
 * 将不同格式的思维导图数据转换为 mind-elixir 的数据格式
 *
 * mind-elixir 数据格式:
 * { nodeData: { topic, id, children?, style?, tags?, image?, branchColor? } }
 */

let _idCounter = 0;

/**
 * 生成唯一节点 ID
 */
function genId(prefix = 'node') {
  _idCounter++;
  return `${prefix}_${Date.now()}_${_idCounter}`;
}

/**
 * 将 jsmind 格式转换为 mind-elixir 格式
 * jsmind: { data: [{ topic, id, children, ... }] } 或 { data: { topic, id, children, ... } }
 * @param {object|string} jsmindData - jsmind 格式数据
 * @returns {object} mind-elixir 格式数据 { nodeData: {...} }
 */
export function jsmindToMindElixir(jsmindData) {
  let data = jsmindData;
  if (typeof data === 'string') {
    data = JSON.parse(data);
  }

  // jsmind 的根节点可能在 data 字段中
  let rootNode;
  if (Array.isArray(data.data)) {
    rootNode = data.data[0];
  } else if (data.data) {
    rootNode = data.data;
  } else if (data.root) {
    rootNode = data.root;
  } else {
    rootNode = data;
  }

  return {
    nodeData: convertJsmindNode(rootNode)
  };
}

/**
 * 递归转换 jsmind 节点为 mind-elixir 节点
 */
function convertJsmindNode(node) {
  if (!node) return null;

  const meiNode = {
    topic: node.topic || node.title || '未命名节点',
    id: node.id || genId(),
  };

  // 复制样式
  if (node.style) {
    meiNode.style = { ...node.style };
  }
  if (node['background-color']) {
    meiNode.style = meiNode.style || {};
    meiNode.style.background = node['background-color'];
  }
  if (node['text-color']) {
    meiNode.style = meiNode.style || {};
    meiNode.style.color = node['text-color'];
  }
  if (node['foreground-color']) {
    meiNode.style = meiNode.style || {};
    meiNode.style.color = node['foreground-color'];
  }

  // 分支颜色
  if (node['branch-color'] || node.branchColor) {
    meiNode.branchColor = node['branch-color'] || node.branchColor;
  }

  // 标签
  if (node.tags && Array.isArray(node.tags)) {
    meiNode.tags = [...node.tags];
  }

  // 图片
  if (node.image) {
    if (typeof node.image === 'string') {
      meiNode.image = { src: node.image };
    } else {
      meiNode.image = { ...node.image };
    }
  }

  // 递归处理子节点
  if (node.children && Array.isArray(node.children) && node.children.length > 0) {
    meiNode.children = node.children.map(child => convertJsmindNode(child));
  }

  // 扩展数据
  if (node.expanded !== undefined) {
    meiNode.expanded = node.expanded;
  }

  return meiNode;
}

/**
 * 将 FreeMind (.mm) XML 格式转换为 mind-elixir 格式
 * FreeMind XML: <map><node TEXT="..."><node TEXT="..."/></node></map>
 * @param {string} xmlString - FreeMind XML 字符串
 * @returns {object} mind-elixir 格式数据 { nodeData: {...} }
 */
export function freemindToMindElixir(xmlString) {
  const parser = new DOMParser();
  const doc = parser.parseFromString(xmlString, 'text/xml');

  // 检查解析错误
  const parseError = doc.querySelector('parsererror');
  if (parseError) {
    throw new Error('FreeMind XML 解析失败: ' + parseError.textContent);
  }

  const rootElement = doc.querySelector('map > node') || doc.querySelector('node');
  if (!rootElement) {
    throw new Error('FreeMind XML 中未找到根节点');
  }

  return {
    nodeData: parseFreemindNode(rootElement)
  };
}

/**
 * 递归解析 FreeMind XML 节点
 */
function parseFreemindNode(element) {
  const node = {
    topic: element.getAttribute('TEXT') || element.getAttribute('text') || '未命名节点',
    id: element.getAttribute('ID') || element.getAttribute('id') || genId(),
  };

  // 颜色
  const color = element.getAttribute('COLOR') || element.getAttribute('color');
  if (color) {
    node.style = node.style || {};
    node.style.color = color;
  }

  const bgColor = element.getAttribute('BACKGROUND_COLOR') || element.getAttribute('bgcolor');
  if (bgColor) {
    node.style = node.style || {};
    node.style.background = bgColor;
  }

  // 子节点
  const childNodes = Array.from(element.children).filter(child => child.tagName.toLowerCase() === 'node');
  if (childNodes.length > 0) {
    node.children = childNodes.map(child => parseFreemindNode(child));
  }

  // 链接
  const link = element.getAttribute('LINK') || element.getAttribute('link');
  if (link) {
    node.hyperlink = link;
  }

  return node;
}

/**
 * 将 mind-elixir 格式数据转换为 jsmind 格式（用于导出兼容）
 * @param {object} meiData - mind-elixir 格式数据
 * @returns {object} jsmind 格式数据
 */
export function mindElixirToJsmind(meiData) {
  if (!meiData || !meiData.nodeData) return { data: [] };

  return {
    data: [convertMeiNodeToJsmind(meiData.nodeData)]
  };
}

/**
 * 递归转换 mind-elixir 节点为 jsmind 节点
 */
function convertMeiNodeToJsmind(node) {
  if (!node) return null;

  const jsNode = {
    topic: node.topic || '未命名节点',
    id: node.id || genId(),
  };

  if (node.style) {
    jsNode.style = { ...node.style };
  }
  if (node.branchColor) {
    jsNode['branch-color'] = node.branchColor;
  }
  if (node.tags) {
    jsNode.tags = [...node.tags];
  }
  if (node.image) {
    jsNode.image = { ...node.image };
  }

  if (node.children && Array.isArray(node.children) && node.children.length > 0) {
    jsNode.children = node.children.map(child => convertMeiNodeToJsmind(child));
  }

  return jsNode;
}

/**
 * 根据文件扩展名自动推断格式并转换为 mind-elixir 格式
 * @param {string} content - 文件内容（JSON 字符串或 XML 字符串）
 * @param {string} ext - 文件扩展名（不含点，如 'json', 'mm', 'xml'）
 * @returns {object} mind-elixir 格式数据 { nodeData: {...} }
 */
export async function inferAndConvert(content, ext) {
  const lowerExt = (ext || '').toLowerCase().replace(/^\./, '');

  switch (lowerExt) {
    case 'json':
      return parseJsonContent(content);

    case 'mm':
    case 'xml':
      return freemindToMindElixir(content);

    case 'xmind':
      // xmind 是 zip 格式，使用 JSZip 解析
      return await xmindToMindElixir(content);

    default:
      // 尝试自动检测
      return autoDetectAndConvert(content);
  }
}

/**
 * 解析 JSON 内容（兼容 mind-elixir 原生格式和 jsmind 格式）
 */
function parseJsonContent(content) {
  let data;
  if (typeof content === 'string') {
    data = JSON.parse(content);
  } else {
    data = content;
  }

  // 如果已经是 mind-elixir 格式（有 nodeData 字段）
  if (data.nodeData) {
    return data;
  }

  // 否则尝试当作 jsmind 格式转换
  return jsmindToMindElixir(data);
}

/**
 * 自动检测内容格式并转换
 */
function autoDetectAndConvert(content) {
  const trimmed = (typeof content === 'string' ? content : '').trim();

  if (trimmed.startsWith('{') || trimmed.startsWith('[')) {
    // JSON 格式
    return parseJsonContent(content);
  } else if (trimmed.startsWith('<')) {
    // XML 格式（可能是 FreeMind .mm）
    return freemindToMindElixir(content);
  } else {
    throw new Error('无法识别的思维导图文件格式');
  }
}

/**
 * 将 xmind 格式转换为 mind-elixir 格式
 * xmind 文件是 ZIP 压缩包，包含 content.json（新版）或 content.xml（旧版）
 * @param {ArrayBuffer|Blob|Uint8Array} content - xmind 文件二进制内容
 * @returns {Promise<object>} mind-elixir 格式数据 { nodeData: {...} }
 */
async function xmindToMindElixir(content) {
  const JSZip = (await import('jszip')).default;

  // 将内容转换为 ArrayBuffer
  let arrayBuffer;
  if (content instanceof ArrayBuffer) {
    arrayBuffer = content;
  } else if (content instanceof Uint8Array) {
    arrayBuffer = content.buffer;
  } else if (content instanceof Blob) {
    arrayBuffer = await content.arrayBuffer();
  } else if (typeof content === 'string') {
    // 字符串可能是 base64 编码或文本
    throw new Error('xmind 文件需要以二进制方式读取，请使用 readMindmapFileAsArrayBuffer');
  } else {
    throw new Error('不支持的 xmind 内容类型');
  }

  const zip = await JSZip.loadAsync(arrayBuffer);

  // 尝试读取 content.json（xmind 8+ 格式）
  const contentJsonFile = zip.file('content.json');
  if (contentJsonFile) {
    const jsonStr = await contentJsonFile.async('string');
    const xmindData = JSON.parse(jsonStr);

    // xmind content.json 是一个数组，取第一个元素的 rootTopic 作为根节点
    const rootTopic = xmindData[0]?.rootTopic;
    if (rootTopic) {
      return {
        nodeData: convertXmindTopicToMei(rootTopic)
      };
    }
  }

  // 尝试读取 content.xml（旧版 xmind 格式）
  const contentXmlFile = zip.file('content.xml');
  if (contentXmlFile) {
    const xmlStr = await contentXmlFile.async('string');
    // 使用 FreeMind 解析器尝试解析 XML 格式
    return freemindToMindElixir(xmlStr);
  }

  throw new Error('xmind 文件中未找到 content.json 或 content.xml，可能是不兼容的版本');
}

/**
 * 递归转换 xmind topic 到 mind-elixir 节点
 */
function convertXmindTopicToMei(topic) {
  const node = {
    topic: topic.title || '未命名节点',
    id: genId('xmind')
  };

  // 处理子主题
  const children = [];
  if (topic.children?.attached && Array.isArray(topic.children.attached)) {
    for (const child of topic.children.attached) {
      children.push(convertXmindTopicToMei(child));
    }
  }
  if (topic.children?.detached && Array.isArray(topic.children.detached)) {
    for (const child of topic.children.detached) {
      children.push(convertXmindTopicToMei(child));
    }
  }

  if (children.length > 0) {
    node.children = children;
  }

  return node;
}

/**
 * 读取文件内容
 * 对于 xmind 文件，使用 ArrayBuffer 方式读取
 * @param {File} file - 文件对象
 * @returns {Promise<{content: string|ArrayBuffer, ext: string}>}
 */
export function readMindmapFile(file) {
  return new Promise((resolve, reject) => {
    const ext = (file.name.split('.').pop() || '').toLowerCase();

    // xmind 文件是 ZIP 二进制格式，需要以 ArrayBuffer 读取
    if (ext === 'xmind') {
      const reader = new FileReader();
      reader.onload = (event) => {
        resolve({ content: event.target.result, ext });
      };
      reader.onerror = () => reject(new Error('读取文件失败'));
      reader.readAsArrayBuffer(file);
      return;
    }

    const reader = new FileReader();
    reader.onload = (event) => {
      resolve({ content: event.target.result, ext });
    };
    reader.onerror = () => reject(new Error('读取文件失败'));
    reader.readAsText(file);
  });
}

/**
 * 创建空的思维导图数据
 * @param {string} topic - 中心主题
 * @returns {object} mind-elixir 格式数据
 */
export function createEmptyMindmap(topic = '中心主题') {
  return {
    nodeData: {
      topic,
      id: genId('root'),
      children: []
    }
  };
}
