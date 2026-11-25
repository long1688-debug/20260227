const COCO_CATEGORIES = [
  { id: 1, name: 'person' }, { id: 2, name: 'bicycle' }, { id: 3, name: 'car' },
  { id: 4, name: 'motorcycle' }, { id: 5, name: 'airplane' }, { id: 6, name: 'bus' },
  { id: 7, name: 'train' }, { id: 8, name: 'truck' }, { id: 9, name: 'boat' },
  { id: 10, name: 'traffic light' }, { id: 11, name: 'fire hydrant' },
  { id: 13, name: 'stop sign' }, { id: 14, name: 'parking meter' }, { id: 15, name: 'bench' },
  { id: 16, name: 'bird' }, { id: 17, name: 'cat' }, { id: 18, name: 'dog' },
  { id: 19, name: 'horse' }, { id: 20, name: 'sheep' }, { id: 21, name: 'cow' },
  { id: 22, name: 'elephant' }, { id: 23, name: 'bear' }, { id: 24, name: 'zebra' },
  { id: 25, name: 'giraffe' }, { id: 27, name: 'backpack' }, { id: 28, name: 'umbrella' },
  { id: 31, name: 'handbag' }, { id: 32, name: 'tie' }, { id: 33, name: 'suitcase' },
  { id: 34, name: 'frisbee' }, { id: 35, name: 'skis' }, { id: 36, name: 'snowboard' },
  { id: 37, name: 'sports ball' }, { id: 38, name: 'kite' }, { id: 39, name: 'baseball bat' },
  { id: 40, name: 'baseball glove' }, { id: 41, name: 'skateboard' }, { id: 42, name: 'surfboard' },
  { id: 43, name: 'tennis racket' }, { id: 44, name: 'bottle' }, { id: 46, name: 'wine glass' },
  { id: 47, name: 'cup' }, { id: 48, name: 'fork' }, { id: 49, name: 'knife' },
  { id: 50, name: 'spoon' }, { id: 51, name: 'bowl' }, { id: 52, name: 'banana' },
  { id: 53, name: 'apple' }, { id: 54, name: 'sandwich' }, { id: 55, name: 'orange' },
  { id: 56, name: 'broccoli' }, { id: 57, name: 'carrot' }, { id: 58, name: 'hot dog' },
  { id: 59, name: 'pizza' }, { id: 60, name: 'donut' }, { id: 61, name: 'cake' },
  { id: 62, name: 'chair' }, { id: 63, name: 'couch' }, { id: 64, name: 'potted plant' },
  { id: 65, name: 'bed' }, { id: 67, name: 'dining table' }, { id: 70, name: 'toilet' },
  { id: 72, name: 'tv' }, { id: 73, name: 'laptop' }, { id: 74, name: 'mouse' },
  { id: 75, name: 'remote' }, { id: 76, name: 'keyboard' }, { id: 77, name: 'cell phone' },
  { id: 78, name: 'microwave' }, { id: 79, name: 'oven' }, { id: 80, name: 'toaster' },
  { id: 81, name: 'sink' }, { id: 82, name: 'refrigerator' }, { id: 83, name: 'book' },
  { id: 84, name: 'clock' }, { id: 85, name: 'vase' }, { id: 86, name: 'scissors' },
  { id: 87, name: 'teddy bear' }, { id: 88, name: 'hair drier' }, { id: 89, name: 'toothbrush' },
]

const CATEGORY_MAP = new Map(COCO_CATEGORIES.map(c => [c.name, c.id]))

function hashId(str) {
  let hash = 0
  for (let i = 0; i < str.length; i++) {
    hash = ((hash << 5) - hash + str.charCodeAt(i)) | 0
  }
  return Math.abs(hash)
}

function bboxToXYWH(bbox) {
  if (Array.isArray(bbox)) {
    const [x1, y1, x2, y2] = bbox
    return { x: x1, y: y1, width: x2 - x1, height: y2 - y1 }
  }
  return { x: bbox.x, y: bbox.y, width: bbox.width, height: bbox.height }
}

function getLabel(det) {
  return det.label || det.class || 'unknown'
}

function getCategoryId(label) {
  return CATEGORY_MAP.get(label) || 90
}

export class FeedbackExporter {
  static toCocoAnnotation(samples) {
    const positiveSamples = samples.filter(s =>
      s.annotationType === 'confirm' || s.annotationType === 'modify' ||
      s.annotationType === 'missed' || s.annotationType === 'relabel'
    )

    const images = []
    const annotations = []
    let annId = 1

    for (const sample of positiveSamples) {
      const imageId = hashId(sample.id)
      images.push({
        id: imageId,
        file_name: `${sample.id}.jpg`,
        width: sample.imageWidth,
        height: sample.imageHeight,
      })

      for (const det of sample.correctedDetections) {
        const { x, y, width, height } = bboxToXYWH(det.bbox || det.bbox)
        annotations.push({
          id: annId++,
          image_id: imageId,
          category_id: getCategoryId(getLabel(det)),
          bbox: [x, y, width, height],
          area: width * height,
          iscrowd: 0,
        })
      }
    }

    return { images, annotations, categories: COCO_CATEGORIES }
  }

  static getStats(samples) {
    const stats = {
      total: samples.length,
      byType: {},
      byClass: {},
      positiveCount: 0,
      negativeCount: 0,
    }

    for (const s of samples) {
      stats.byType[s.annotationType] = (stats.byType[s.annotationType] || 0) + 1

      if (s.annotationType === 'false_positive') {
        stats.negativeCount++
      } else {
        stats.positiveCount++
      }

      for (const det of s.correctedDetections || []) {
        const label = getLabel(det)
        stats.byClass[label] = (stats.byClass[label] || 0) + 1
      }
    }

    return stats
  }

  static async exportToDir(samples, writeFn) {
    const coco = this.toCocoAnnotation(samples)
    const stats = this.getStats(samples)

    await writeFn('annotations/instances_feedback.json', JSON.stringify(coco, null, 2))

    for (const image of coco.images) {
      const sample = samples.find(s => hashId(s.id) === image.id)
      if (sample) {
        const base64Data = sample.imageBase64.includes(',')
          ? sample.imageBase64.split(',')[1]
          : sample.imageBase64
        await writeFn(`images/${image.file_name}`, base64Data, 'base64')
      }
    }

    return {
      imageCount: coco.images.length,
      annotationCount: coco.annotations.length,
      stats,
    }
  }
}
