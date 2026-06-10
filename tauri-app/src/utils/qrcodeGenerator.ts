/**
 * 本地二维码生成工具
 * 替代外部 API (api.qrserver.com)，避免网络依赖和国内访问问题
 */
import QRCode from 'qrcode'

/**
 * 生成二维码 Data URL（Base64 图片）
 * @param text 二维码内容文本
 * @param size 二维码尺寸（像素），默认 300
 * @returns Base64 编码的 PNG 图片 Data URL
 */
export async function generateQrCodeDataUrl(text: string, size: number = 300): Promise<string> {
  try {
    const dataUrl = await QRCode.toDataURL(text, {
      width: size,
      margin: 2,
      color: {
        dark: '#000000',
        light: '#ffffff'
      },
      errorCorrectionLevel: 'M'
    })
    return dataUrl
  } catch (error) {
    console.error('[二维码生成] 本地生成失败:', error)
    throw new Error('二维码生成失败: ' + (error instanceof Error ? error.message : String(error)))
  }
}

/**
 * 生成二维码 SVG 字符串
 * @param text 二维码内容文本
 * @param size 二维码尺寸（像素），默认 300
 * @returns SVG 字符串
 */
export async function generateQrCodeSvg(text: string, size: number = 300): Promise<string> {
  try {
    const svg = await QRCode.toString(text, {
      type: 'svg',
      width: size,
      margin: 2,
      errorCorrectionLevel: 'M'
    })
    return svg
  } catch (error) {
    console.error('[二维码生成] SVG生成失败:', error)
    throw new Error('二维码SVG生成失败: ' + (error instanceof Error ? error.message : String(error)))
  }
}
