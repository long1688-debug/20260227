/**
 * Video Segment Linker - 视频片段关联
 *
 * 功能：
 * 1. 评分事件→视频片段关联
 * 2. 视频片段查询接口
 * 3. 时间戳标记与缓冲
 */

class VideoSegment {
  constructor(id, startTime, endTime, annotations = []) {
    this.id = id
    this.startTime = startTime
    this.endTime = endTime
    this.annotations = annotations
    this.stepId = null
    this.eventType = null
  }
}

class Annotation {
  constructor(type, data, timestamp) {
    this.type = type
    this.data = data
    this.timestamp = timestamp
  }
}

class SegmentMarker {
  constructor(stepId, timestamp, eventType, scoreEvent) {
    this.stepId = stepId
    this.timestamp = timestamp
    this.eventType = eventType
    this.scoreEvent = scoreEvent
  }
}

export class VideoSegmentLinker {
  constructor() {
    this.segments = new Map()
    this.markers = new Map()
    this.bufferMs = 500
  }

  /**
   * 添加评分事件时间戳标记
   */
  addMarker(executionId, marker) {
    if (!this.markers.has(executionId)) {
      this.markers.set(executionId, [])
    }
    this.markers.get(executionId).push(marker)
  }

  /**
   * 从标记创建视频片段
   */
  createSegmentsFromMarkers(executionId) {
    const markers = this.markers.get(executionId)
    if (!markers || markers.length === 0) {return []}

    markers.sort((a, b) => a.timestamp - b.timestamp)

    const segments = []
    for (let i = 0; i < markers.length; i++) {
      const marker = markers[i]
      const startTime = marker.timestamp - this.bufferMs
      const endTime = i < markers.length - 1
        ? markers[i + 1].timestamp + this.bufferMs
        : marker.timestamp + this.bufferMs

      const segment = new VideoSegment(
        `seg_${executionId}_${i}`,
        startTime,
        endTime,
        [],
      )
      segment.stepId = marker.stepId
      segment.eventType = marker.eventType

      segments.push(segment)
    }

    if (!this.segments.has(executionId)) {
      this.segments.set(executionId, [])
    }
    this.segments.get(executionId).push(...segments)

    return segments
  }

  /**
   * 关联评分报告中的视频片段引用
   */
  linkScoreReport(executionId, scoreReport) {
    if (!scoreReport || !scoreReport.videoSegmentRefs) {return scoreReport}

    const segments = this.segments.get(executionId) || []
    const linkedSegments = []

    scoreReport.videoSegmentRefs.forEach(ref => {
      const segment = segments.find(s => s.id === ref.segmentId)
      if (segment) {
        linkedSegments.push({
          ...ref,
          segment
        })
      }
    })

    scoreReport.linkedVideoSegments = linkedSegments
    return scoreReport
  }

  /**
   * 查询视频片段
   */
  getVideoSegments(executionId, stepId = null, timeRange = null) {
    let segments = this.segments.get(executionId) || []

    if (stepId) {
      segments = segments.filter(s => s.stepId === stepId)
    }

    if (timeRange) {
      segments = segments.filter(s =>
        s.startTime >= timeRange.start && s.endTime <= timeRange.end
      )
    }

    return segments
  }

  /**
   * 添加标注到片段
   */
  addAnnotation(executionId, segmentId, annotation) {
    const segments = this.segments.get(executionId)
    if (!segments) {return}

    const segment = segments.find(s => s.id === segmentId)
    if (segment) {
      segment.annotations.push(annotation)
    }
  }

  /**
   * 获取片段的标注
   */
  getAnnotations(executionId, segmentId, annotationType = null) {
    const segments = this.segments.get(executionId)
    if (!segments) {return []}

    const segment = segments.find(s => s.id === segmentId)
    if (!segment) {return []}

    if (annotationType) {
      return segment.annotations.filter(a => a.type === annotationType)
    }

    return segment.annotations
  }

  setBufferMs(ms) {
    this.bufferMs = ms
  }

  clear(executionId = null) {
    if (executionId) {
      this.segments.delete(executionId)
      this.markers.delete(executionId)
    } else {
      this.segments.clear()
      this.markers.clear()
    }
  }
}

export default {
  VideoSegmentLinker,
  VideoSegment,
  Annotation,
  SegmentMarker
}
