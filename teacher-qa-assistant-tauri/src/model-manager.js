export class ModelManager {
  constructor() {
    this.modelsDir = './models/qa-model/';
    this.currentModel = null;
    this.downloadProgress = 0;
    this.onProgressCallback = null;
    this.onCompleteCallback = null;
    this.onErrorCallback = null;

    this.availableModels = {
      'qwen2.5-0.5b': {
        name: 'Qwen2.5-0.5B',
        description: '轻量级中文模型，约 300MB',
        size: '300MB',
        quality: '中等',
        url: 'https://huggingface.co/onnx-community/Qwen2.5-0.5B-Instruct-ONNX/resolve/main/q4f16/decoder_model.onnx',
        tokenizerUrl: 'https://huggingface.co/onnx-community/Qwen2.5-0.5B-Instruct-ONNX/resolve/main/tokenizer.json',
        configUrl: 'https://huggingface.co/onnx-community/Qwen2.5-0.5B-Instruct-ONNX/resolve/main/config.json',
        recommended: true
      },
      'qwen2.5-1.5b': {
        name: 'Qwen2.5-1.5B',
        description: '中等中文模型，约 900MB',
        size: '900MB',
        quality: '良好',
        url: 'https://huggingface.co/onnx-community/Qwen2.5-1.5B-Instruct-ONNX/resolve/main/q4f16/decoder_model.onnx',
        tokenizerUrl: 'https://huggingface.co/onnx-community/Qwen2.5-1.5B-Instruct-ONNX/resolve/main/tokenizer.json',
        configUrl: 'https://huggingface.co/onnx-community/Qwen2.5-1.5B-Instruct-ONNX/resolve/main/config.json',
        recommended: false
      },
      'phi-3-mini': {
        name: 'Phi-3-Mini',
        description: '微软小模型，约 1.5GB',
        size: '1.5GB',
        quality: '优秀',
        url: 'https://huggingface.co/microsoft/Phi-3-mini-4k-instruct-onnx/resolve/main/cpu_and_mobile/cpu-int4-rtn-block-32-acc-level-4/phi-3-mini-4k-instruct-cpu.onnx',
        tokenizerUrl: 'https://huggingface.co/microsoft/Phi-3-mini-4k-instruct-onnx/resolve/main/cpu_and_mobile/cpu-int4-rtn-block-32-acc-level-4/tokenizer.json',
        configUrl: 'https://huggingface.co/microsoft/Phi-3-mini-4k-instruct-onnx/resolve/main/cpu_and_mobile/cpu-int4-rtn-block-32-acc-level-4/config.json',
        recommended: false
      }
    };
  }

  async init() {
    await this.checkExistingModels();
  }

  async checkExistingModels() {
    try {
      const response = await fetch(this.modelsDir + 'model.onnx');
      if (response.ok) {
        this.currentModel = 'local';
        console.log('检测到本地模型');
        return true;
      }
    } catch (error) {
      console.log('未检测到本地模型');
    }
    return false;
  }

  getAvailableModels() {
    return this.availableModels;
  }

  async downloadModel(modelId, options = {}) {
    const model = this.availableModels[modelId];
    if (!model) {
      throw new Error('未知的模型: ' + modelId);
    }

    try {
      this.downloadProgress = 0;
      this.reportProgress(0, '开始下载模型...');

      await this.downloadFile(
        model.url,
        this.modelsDir + 'model.onnx',
        (progress) => {
          this.downloadProgress = progress * 0.6;
          this.reportProgress(this.downloadProgress, '下载模型文件中...');
        }
      );

      this.reportProgress(0.6, '下载分词器...');
      await this.downloadFile(
        model.tokenizerUrl,
        this.modelsDir + 'tokenizer.json',
        (progress) => {
          this.downloadProgress = 0.6 + progress * 0.3;
          this.reportProgress(this.downloadProgress, '下载分词器中...');
        }
      );

      this.reportProgress(0.9, '下载配置文件...');
      await this.downloadFile(
        model.configUrl,
        this.modelsDir + 'config.json',
        (progress) => {
          this.downloadProgress = 0.9 + progress * 0.1;
          this.reportProgress(this.downloadProgress, '下载配置中...');
        }
      );

      this.currentModel = modelId;
      this.reportProgress(1, '模型下载完成！');
      this.reportComplete(modelId);

    } catch (error) {
      console.error('模型下载失败:', error);
      this.reportError('模型下载失败: ' + error.message);
      throw error;
    }
  }

  async downloadFile(url, destPath, onProgress) {
    const response = await fetch(url);

    if (!response.ok) {
      throw new Error('下载失败: ' + response.statusText);
    }

    const contentLength = response.headers.get('content-length');
    const total = parseInt(contentLength, 10);
    let loaded = 0;

    const reader = response.body.getReader();
    const chunks = [];

    while (true) {
      const { done, value } = await reader.read();

      if (done) break;

      chunks.push(value);
      loaded += value.length;

      if (onProgress && total) {
        onProgress(loaded / total);
      }
    }

    const blob = new Blob(chunks);
    return blob;
  }

  reportProgress(progress, message) {
    if (this.onProgressCallback) {
      this.onProgressCallback(progress, message);
    }
  }

  reportComplete(modelId) {
    if (this.onCompleteCallback) {
      this.onCompleteCallback(modelId);
    }
  }

  reportError(error) {
    if (this.onErrorCallback) {
      this.onErrorCallback(error);
    }
  }

  onProgress(callback) {
    this.onProgressCallback = callback;
  }

  onComplete(callback) {
    this.onCompleteCallback = callback;
  }

  onError(callback) {
    this.onErrorCallback = callback;
  }

  async deleteModel(modelId) {
    console.log('删除模型:', modelId);
  }

  getCurrentModel() {
    return this.currentModel;
  }

  hasModel() {
    return this.currentModel !== null;
  }
}
