import * as ort from 'onnxruntime-web';

export class QAModelEngine {
  constructor() {
    this.session = null;
    this.tokenizer = null;
    this.isLoaded = false;
    this.modelPath = null;
    this.modelConfig = null;
  }

  async init() {
    await this.loadModel();
  }

  async loadModel() {
    try {
      const modelPath = this.getModelPath();

      if (!await this.checkModelExists(modelPath)) {
        console.warn('模型文件不存在，使用模拟模式');
        this.isLoaded = false;
        return;
      }

      console.log('正在加载 ONNX 模型...');

      this.session = await ort.InferenceSession.create(modelPath, {
        executionProviders: ['wasm'],
        graphOptimizationLevel: 'all'
      });

      await this.loadTokenizer();
      await this.loadModelConfig();

      this.isLoaded = true;
      console.log('✅ 模型加载成功');

    } catch (error) {
      console.warn('模型加载失败，使用模拟模式:', error);
      this.isLoaded = false;
    }
  }

  getModelPath() {
    return './models/qa-model/model.onnx';
  }

  async checkModelExists(modelPath) {
    try {
      const response = await fetch(modelPath, { method: 'HEAD' });
      return response.ok;
    } catch (error) {
      return false;
    }
  }

  async loadTokenizer() {
    try {
      const response = await fetch('./models/qa-model/tokenizer.json');
      if (response.ok) {
        const tokenizerData = await response.json();
        this.tokenizer = {
          vocab: tokenizerData.model?.vocab || {},
          encode: (text) => this.simpleTokenize(text, tokenizerData),
          decode: (ids) => this.simpleDetokenize(ids, tokenizerData)
        };
        console.log('分词器加载成功');
      }
    } catch (error) {
      console.warn('分词器加载失败，使用简单分词:', error);
      this.tokenizer = null;
    }
  }

  async loadModelConfig() {
    try {
      const response = await fetch('./models/qa-model/config.json');
      if (response.ok) {
        this.modelConfig = await response.json();
        console.log('模型配置加载成功');
      }
    } catch (error) {
      console.warn('模型配置加载失败:', error);
      this.modelConfig = null;
    }
  }

  simpleTokenize(text, tokenizerData) {
    if (tokenizerData && tokenizerData.model?.vocab) {
      const vocab = tokenizerData.model.vocab;
      const tokens = [];
      const words = text.split('');

      for (const char of words) {
        if (vocab[char] !== undefined) {
          tokens.push(vocab[char]);
        } else {
          tokens.push(vocab['[UNK]'] || 100);
        }
      }

      return [vocab['[CLS]'] || 101, ...tokens.slice(0, 510), vocab['[SEP]'] || 102];
    }

    return this.fallbackTokenize(text);
  }

  simpleDetokenize(ids, tokenizerData) {
    if (tokenizerData && tokenizerData.model?.vocab) {
      const reverseVocab = {};
      for (const [key, value] of Object.entries(tokenizerData.model.vocab)) {
        reverseVocab[value] = key;
      }

      const tokens = ids.map(id => reverseVocab[id] || '');
      return tokens.join('').replace('[CLS]', '').replace('[SEP]', '').trim();
    }

    return this.fallbackDetokenize(ids);
  }

  fallbackTokenize(text) {
    const tokens = [];
    const chars = text.split('');

    for (const char of chars) {
      tokens.push(char.charCodeAt(0));
    }

    return [101, ...tokens.slice(0, 510), 102];
  }

  fallbackDetokenize(ids) {
    const tokens = ids.filter(id => id > 0 && id < 65536);
    return String.fromCharCode(...tokens).trim();
  }

  async tokenize(text) {
    if (this.tokenizer) {
      return this.tokenizer.encode(text);
    }
    return this.fallbackTokenize(text);
  }

  detokenize(ids) {
    if (this.tokenizer) {
      return this.tokenizer.decode(ids);
    }
    return this.fallbackDetokenize(ids);
  }

  async generate(question, options = {}) {
    const {
      maxTokens = 256,
      temperature = 0.7,
      topP = 0.9
    } = options;

    if (!this.isLoaded || !this.session) {
      return this.generateMockAnswer(question);
    }

    try {
      const inputIds = await this.tokenize(question);

      const feeds = {};
      feeds['input_ids'] = new ort.Tensor('int64', inputIds, [1, inputIds.length]);
      feeds['attention_mask'] = new ort.Tensor('int64',
        new Array(inputIds.length).fill(1), [1, inputIds.length]);

      const runOptions = {
        maxTokens: maxTokens,
        temperature: temperature,
        topP: topP
      };

      const outputs = await this.session.run(feeds, runOptions);

      let outputIds;
      if (outputs['output_ids']) {
        outputIds = outputs['output_ids'].data;
      } else if (outputs['logits']) {
        outputIds = this.sampleFromLogits(outputs['logits'], temperature, topP);
      } else {
        const firstOutput = Object.values(outputs)[0];
        outputIds = firstOutput.data;
      }

      const answer = this.detokenize(outputIds);

      return answer || this.generateMockAnswer(question);

    } catch (error) {
      console.error('推理失败:', error);
      return this.generateMockAnswer(question);
    }
  }

  sampleFromLogits(logits, temperature, topP) {
    const logitsArray = Array.from(logits.data);

    const maxLogit = Math.max(...logitsArray);
    const expLogits = logitsArray.map(l => Math.exp((l - maxLogit) / temperature));
    const sumExp = expLogits.reduce((a, b) => a + b, 0);
    const probs = expLogits.map(e => e / sumExp);

    let cumulativeProb = 0;
    const sortedIndices = logitsArray
      .map((l, i) => ({ logit: l, index: i }))
      .sort((a, b) => b.logit - a.logit);

    const topIndices = [];
    for (const item of sortedIndices) {
      cumulativeProb += probs[item.index];
      topIndices.push(item.index);
      if (cumulativeProb >= topP) break;
    }

    const randomIndex = Math.floor(Math.random() * topIndices.length);
    return [topIndices[randomIndex]];
  }

  generateMockAnswer(question) {
    const answers = {
      '如何': '建议您采用以下步骤：首先明确教学目标，然后选择合适的教学方法，最后进行课堂评估。',
      '什么': '这是一个很好的问题。根据教学理论，建议您参考相关教材和教学大纲。',
      '怎么': '可以按照以下流程：准备阶段、实施阶段、总结阶段。每个阶段都有具体的操作要点。',
      'default': '感谢您的提问。作为离线问答助手，我基于本地知识库为您提供参考建议。如需更详细的解答，请补充说明您的问题。'
    };

    for (const [key, value] of Object.entries(answers)) {
      if (key !== 'default' && question.includes(key)) {
        return value;
      }
    }

    return answers['default'];
  }

  async unload() {
    if (this.session) {
      this.session = null;
      this.isLoaded = false;
    }
  }

  getStatus() {
    return {
      isLoaded: this.isLoaded,
      hasTokenizer: !!this.tokenizer,
      hasConfig: !!this.modelConfig,
      modelPath: this.modelPath
    };
  }
}
