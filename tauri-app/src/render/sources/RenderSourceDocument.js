/**
 * RenderSourceDocument - 文档数据源
 * 支持 PDF、Word、Excel、PPT 等文档类型
 * PDF 使用 pdfjs-dist 直接渲染到 Canvas
 * 其他文档类型通过 URL 加载图片或由上层转换为图片
 */
import { RenderSource } from './RenderSource.js';
import * as pdfjsLib from 'pdfjs-dist';

// 设置 PDF.js worker（pdfjs-dist v4 使用 .mjs 格式）
pdfjsLib.GlobalWorkerOptions.workerSrc = new URL('pdfjs-dist/build/pdf.worker.min.mjs', import.meta.url).href;

export class RenderSourceDocument extends RenderSource {
  constructor(options = {}) {
    super({ ...options, type: 'document' });

    this._contentType = options.contentType || 'pdf';  // pdf, image, word, excel, ppt
    this._page = options.page || 1;
    this._pdfDoc = null;
    this._pdfTotalPages = 0;
    this._canvas = null;
    this._width = options.width || 1280;
    this._height = options.height || 720;
    this._renderTask = null;
  }

  /**
   * 初始化文档
   */
  async _initialize() {
    // 创建内部 Canvas 用于渲染
    this._canvas = document.createElement('canvas');
    this._canvas.width = this._width;
    this._canvas.height = this._height;

    if (this._contentType === 'pdf') {
      await this._loadPdf();
    } else {
      // 非PDF文档，使用图片方式加载
      await this._loadImageDocument();
    }
  }

  /**
   * 加载 PDF 文档
   */
  async _loadPdf() {
    if (!this._url) {
      console.warn('[RenderSourceDocument] PDF 缺少 URL');
      return;
    }

    try {
      console.log('[RenderSourceDocument] 加载 PDF:', this._url);
      const loadingTask = pdfjsLib.getDocument(this._url);
      this._pdfDoc = await loadingTask.promise;
      this._pdfTotalPages = this._pdfDoc.numPages;
      console.log(`[RenderSourceDocument] PDF 已加载: ${this._pdfTotalPages} 页`);

      await this._renderPdfPage();
    } catch (error) {
      console.error('[RenderSourceDocument] 加载 PDF 失败:', error);
      throw error;
    }
  }

  /**
   * 渲染当前 PDF 页面到内部 Canvas
   */
  async _renderPdfPage() {
    if (!this._pdfDoc || !this._canvas) {return;}

    // 取消上一次未完成的渲染
    if (this._renderTask) {
      try { this._renderTask.cancel(); } catch (e) { /* ignore */ }
      this._renderTask = null;
    }

    try {
      const page = await this._pdfDoc.getPage(this._page);
      const ctx = this._canvas.getContext('2d');

      // 计算适应 Canvas 的缩放比例
      const viewport0 = page.getViewport({ scale: 1 });
      const scale = Math.min(
        this._canvas.width / viewport0.width,
        this._canvas.height / viewport0.height
      );
      const viewport = page.getViewport({ scale });

      // 清空背景
      ctx.fillStyle = '#FFFFFF';
      ctx.fillRect(0, 0, this._canvas.width, this._canvas.height);

      // 居中渲染
      const offsetX = (this._canvas.width - viewport.width) / 2;
      const offsetY = (this._canvas.height - viewport.height) / 2;
      ctx.save();
      ctx.translate(offsetX, offsetY);

      this._renderTask = page.render({
        canvasContext: ctx,
        viewport: viewport
      });

      await this._renderTask.promise;
      this._renderTask = null;
      ctx.restore();

      // 更新尺寸
      this._width = this._canvas.width;
      this._height = this._canvas.height;

      console.log(`[RenderSourceDocument] PDF 第 ${this._page} 页渲染完成`);
    } catch (error) {
      if (error.name === 'RenderingCancelledException') {
        console.log('[RenderSourceDocument] PDF 渲染已取消（正常）');
      } else {
        console.error('[RenderSourceDocument] 渲染 PDF 页面失败:', error);
      }
      this._renderTask = null;
    }
  }

  /**
   * 以图片方式加载文档（Word/Excel/PPT 转图片后的 URL）
   */
  async _loadImageDocument() {
    if (!this._url) {return;}

    return new Promise((resolve, reject) => {
      const img = new Image();
      img.crossOrigin = 'anonymous';
      img.onload = () => {
        const ctx = this._canvas.getContext('2d');
        const scale = Math.min(
          this._canvas.width / img.width,
          this._canvas.height / img.height
        );
        const drawWidth = img.width * scale;
        const drawHeight = img.height * scale;
        const x = (this._canvas.width - drawWidth) / 2;
        const y = (this._canvas.height - drawHeight) / 2;

        ctx.fillStyle = '#FFFFFF';
        ctx.fillRect(0, 0, this._canvas.width, this._canvas.height);
        ctx.drawImage(img, x, y, drawWidth, drawHeight);

        this._width = this._canvas.width;
        this._height = this._canvas.height;
        resolve();
      };
      img.onerror = () => reject(new Error(`加载文档图片失败: ${this._url}`));
      img.src = this._url;
    });
  }

  /**
   * 获取 Canvas（供 RenderBox 渲染）
   */
  get canvas() {
    return this._canvas;
  }

  /**
   * 获取尺寸
   */
  get width() { return this._width; }
  get height() { return this._height; }

  /**
   * 获取 PDF 总页数
   */
  get totalPages() {
    return this._pdfTotalPages;
  }

  /**
   * 获取当前页码
   */
  get currentPage() {
    return this._page;
  }

  /**
   * 设置当前页码并重新渲染
   */
  async setPage(page) {
    if (!this._pdfDoc) {return;}
    if (page < 1 || page > this._pdfTotalPages) {return;}
    this._page = page;
    await this._renderPdfPage();
    this._emit('updated');
  }

  /**
   * 下一页
   */
  async nextPage() {
    if (this._page < this._pdfTotalPages) {
      await this.setPage(this._page + 1);
    }
  }

  /**
   * 上一页
   */
  async prevPage() {
    if (this._page > 1) {
      await this.setPage(this._page - 1);
    }
  }

  /**
   * 销毁
   */
  destroy() {
    if (this._renderTask) {
      try { this._renderTask.cancel(); } catch (e) { /* ignore */ }
      this._renderTask = null;
    }
    if (this._pdfDoc) {
      this._pdfDoc.destroy().catch(() => {});
      this._pdfDoc = null;
    }
    this._canvas = null;
    super.destroy();
  }
}
