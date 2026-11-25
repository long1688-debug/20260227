/**
 * MediaPipe姿态估计服务
 */
export class PoseEstimator {
  constructor() {
    this.pose = null
    this.isInitialized = false
  }

  async initialize() {
    if (this.isInitialized) {return}
    try {
      const { Pose } = await import('@mediapipe/pose')
      this.pose = new Pose({
        locateFile: (file) => `/mediapipe/pose/${file}`
      })
      this.pose.setOptions({
        modelComplexity: 1,
        smoothLandmarks: true,
        minDetectionConfidence: 0.5,
        minTrackingConfidence: 0.5
      })
      this.isInitialized = true
    } catch (error) {
      console.error('[PoseEstimator] 初始化失败:', error)
      throw error
    }
  }

  async processFrame(videoElement) {
    if (!this.isInitialized) {await this.initialize()}
    return new Promise((resolve) => {
      this.pose.onResults((results) => resolve(results))
      this.pose.send({ image: videoElement })
    })
  }

  calculateAngle(landmarks, p1, p2, p3) {
    const a = landmarks[p1]
    const b = landmarks[p2]
    const c = landmarks[p3]
    if (!a || !b || !c) {return null}
    const v1 = { x: a.x - b.x, y: a.y - b.y }
    const v2 = { x: c.x - b.x, y: c.y - b.y }
    const dot = v1.x * v2.x + v1.y * v2.y
    const mag1 = Math.sqrt(v1.x ** 2 + v1.y ** 2)
    const mag2 = Math.sqrt(v2.x ** 2 + v2.y ** 2)
    if (mag1 === 0 || mag2 === 0) {return null}
    return Math.acos(Math.min(1, Math.max(-1, dot / (mag1 * mag2)))) * 180 / Math.PI
  }

  destroy() {
    if (this.pose) {
      this.pose.close()
      this.pose = null
    }
    this.isInitialized = false
  }
}

export default PoseEstimator