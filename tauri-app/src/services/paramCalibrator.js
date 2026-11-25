const CALIBRATE_INTERVAL = 100
const MIN_SAMPLES_FOR_CALIBRATION = 100
const CHANGE_THRESHOLD_RATIO = 0.1

export class WelfordAccumulator {
  constructor() {
    this._count = 0
    this._mean = 0
    this._m2 = 0
  }

  add(value) {
    this._count++
    const delta = value - this._mean
    this._mean += delta / this._count
    const delta2 = value - this._mean
    this._m2 += delta * delta2
  }

  get mean() {
    return this._mean
  }

  get std() {
    if (this._count < 2) {return 0}
    return Math.sqrt(this._m2 / (this._count - 1))
  }

  get count() {
    return this._count
  }

  reset() {
    this._count = 0
    this._mean = 0
    this._m2 = 0
  }
}

export class ParamCalibrator {
  constructor(adaptiveStore) {
    this.store = adaptiveStore

    this._eyeOpennessAcc = new WelfordAccumulator()
    this._headYawAcc = new WelfordAccumulator()

    this._confidenceHist = new Array(10).fill(0)
    this._confidenceTotal = 0

    this._ruleAccumulators = new Map()

    this._frameCounter = 0
    this._sampleCounter = 0
  }

  updateAttentionBaseline(keypoints) {
    if (!keypoints || keypoints.length < 5) {return}

    const leftEye = keypoints[1]
    const rightEye = keypoints[2]
    const leftEar = keypoints[3]
    const rightEar = keypoints[4]
    const nose = keypoints[0]

    if (leftEye?.confidence > 0.3 && rightEye?.confidence > 0.3) {
      const eyeDist = Math.abs(rightEye.x - leftEye.x)
      let earDist = eyeDist * 1.5
      if (leftEar?.confidence > 0.3 && rightEar?.confidence > 0.3) {
        earDist = Math.max(Math.abs(rightEar.x - leftEar.x), 1)
      }
      const ratio = earDist > 1 ? Math.min(eyeDist / earDist, 1.0) : 0.5
      const eyeOpenness = ratio * (leftEye.confidence + rightEye.confidence) / 2
      this._eyeOpennessAcc.add(eyeOpenness)
    }

    if (nose?.confidence > 0.3 && leftEye?.confidence > 0.3 && rightEye?.confidence > 0.3) {
      const eyeMidX = (leftEye.x + rightEye.x) / 2
      const eyeDist = Math.abs(rightEye.x - leftEye.x)
      if (eyeDist > 1) {
        const headYaw = ((nose.x - eyeMidX) / eyeDist) * 90
        this._headYawAcc.add(headYaw)
      }
    }

    this._sampleCounter++
    if (this._sampleCounter % CALIBRATE_INTERVAL === 0) {
      this._calibrateAttention()
    }
  }

  _calibrateAttention() {
    if (this._eyeOpennessAcc.count < MIN_SAMPLES_FOR_CALIBRATION) {return}

    const eyeMean = this._eyeOpennessAcc.mean
    const eyeStd = this._eyeOpennessAcc.std
    const yawMean = this._headYawAcc.mean
    const yawStd = this._headYawAcc.std

    const old = this.store.attentionBaseline
    const eyeChange = Math.abs(eyeMean - old.eyeOpennessMean) / Math.max(old.eyeOpennessMean, 0.01)
    const yawChange = Math.abs(yawStd - old.headYawStd) / Math.max(old.headYawStd, 0.01)

    if (eyeChange > CHANGE_THRESHOLD_RATIO || yawChange > CHANGE_THRESHOLD_RATIO || !old.calibrated) {
      this.store.updateAttentionBaseline({
        eyeOpennessMean: eyeMean,
        eyeOpennessStd: eyeStd,
        headYawMean: yawMean,
        headYawStd: yawStd,
        sampleCount: this._eyeOpennessAcc.count,
        calibrated: true,
      })
      this.store.save()
      console.log(`[Calibrator] 专注度基线已校准: eyeMean=${eyeMean.toFixed(3)}, eyeStd=${eyeStd.toFixed(3)}, yawStd=${yawStd.toFixed(1)}`)
    }
  }

  getAttentionScore(eyeOpenness, headYaw) {
    const baseline = this.store.attentionBaseline
    if (!baseline.calibrated) {return null}

    const eyeZ = (eyeOpenness - baseline.eyeOpennessMean) / Math.max(baseline.eyeOpennessStd, 0.01)
    const yawZ = Math.abs(headYaw - baseline.headYawMean) / Math.max(baseline.headYawStd, 0.01)

    let score = 50
    score += Math.max(-25, Math.min(15, eyeZ * 10))
    score -= Math.max(0, Math.min(35, (yawZ - 1) * 15))

    return Math.max(0, Math.min(100, score))
  }

  updateConfidenceDist(confidences) {
    if (!confidences || confidences.length === 0) {return}
    for (const conf of confidences) {
      const bucket = Math.min(9, Math.floor(conf * 10))
      this._confidenceHist[bucket]++
      this._confidenceTotal++
    }

    this._frameCounter++
    if (this._frameCounter % CALIBRATE_INTERVAL === 0) {
      this._calibrateYoloThreshold()
    }
  }

  _calibrateYoloThreshold() {
    if (this._confidenceTotal < MIN_SAMPLES_FOR_CALIBRATION) {return}

    let cumulative = 0
    const targetCount = this._confidenceTotal * 0.25
    let threshold = 0.5

    for (let i = 0; i < 10; i++) {
      cumulative += this._confidenceHist[i]
      if (cumulative >= targetCount) {
        threshold = (i + 1) / 10
        break
      }
    }

    threshold = Math.max(0.2, Math.min(0.7, threshold))

    const old = this.store.params.yoloThreshold
    const change = Math.abs(threshold - old.value) / Math.max(old.value, 0.01)
    if (change > CHANGE_THRESHOLD_RATIO || !old.adaptiveEnabled) {
      this.store.updateYoloThreshold({
        value: threshold,
        confidenceDist: [...this._confidenceHist],
        adaptiveEnabled: true,
      })
      this.store.save()
      console.log(`[Calibrator] YOLO 阈值自适应: ${old.value.toFixed(2)} → ${threshold.toFixed(2)}`)
    }
  }

  learnRuleThreshold(ruleId, value) {
    if (!this._ruleAccumulators.has(ruleId)) {
      this._ruleAccumulators.set(ruleId, new WelfordAccumulator())
    }
    const acc = this._ruleAccumulators.get(ruleId)
    acc.add(value)

    if (acc.count % CALIBRATE_INTERVAL === 0 && acc.count >= MIN_SAMPLES_FOR_CALIBRATION) {
      const mean = acc.mean
      const std = acc.std
      const threshold = mean + 2 * std

      const old = this.store.params.poseRuleThresholds[ruleId]
      const change = old ? Math.abs(threshold - old.threshold) / Math.max(Math.abs(old.threshold), 0.01) : 1
      if (change > CHANGE_THRESHOLD_RATIO || !old) {
        this.store.learnRuleThreshold(ruleId, {
          mean,
          std,
          threshold,
          sampleCount: acc.count,
        })
        this.store.save()
        console.log(`[Calibrator] 规则 ${ruleId} 阈值学习: μ=${mean.toFixed(2)}, σ=${std.toFixed(2)}, threshold=${threshold.toFixed(2)}`)
      }
    }
  }

  getRuleThreshold(ruleId) {
    return this.store.poseRuleThreshold(ruleId)
  }

  calibrateFireParams(samples) {
    if (!samples || samples.length < 50) {return}

    let rSum = 0, gSum = 0, bSum = 0
    let rMin = 255, rHighCount = 0
    for (const s of samples) {
      rSum += s.r; gSum += s.g; bSum += s.b
      if (s.r < rMin) {rMin = s.r}
      if (s.r > 200) {rHighCount++}
    }
    const n = samples.length
    const rMean = rSum / n
    const gMean = gSum / n
    const bMean = bSum / n

    const rOverG = rMean / Math.max(gMean, 1)
    const rOverB = rMean / Math.max(bMean, 1)

    this.store.updateFireParams({
      rMin: Math.max(120, rMin * 0.9),
      rOverG: Math.max(1.2, rOverG * 0.9),
      rOverB: Math.max(1.5, rOverB * 0.9),
      rHigh: rHighCount > n * 0.5 ? 200 : 180,
      calibrated: true,
    })
    this.store.save()
    console.log(`[Calibrator] 火焰参数校准: rMin=${rMin.toFixed(0)}, r/g=${rOverG.toFixed(2)}, r/b=${rOverB.toFixed(2)}`)
  }

  reset() {
    this._eyeOpennessAcc.reset()
    this._headYawAcc.reset()
    this._confidenceHist.fill(0)
    this._confidenceTotal = 0
    this._frameCounter = 0
    this._sampleCounter = 0
    this._ruleAccumulators.clear()
    this.store.reset()
  }
}
