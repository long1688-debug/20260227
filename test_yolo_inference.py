import numpy as np
from PIL import Image
import onnxruntime as ort
import requests
import io
import sys

MODEL_PATH = r"F:/20260227/tauri-app/models/yolov8n.onnx"
INPUT_SIZE = 640


def download_test_image():
    """Download a sample image with a person from a public domain source."""
    # Using a Wikimedia Commons public domain image (people on street)
    url = "https://upload.wikimedia.org/wikipedia/commons/thumb/0/0b/People_on_street.jpg/640px-People_on_street.jpg"
    try:
        response = requests.get(url, timeout=30)
        response.raise_for_status()
        img = Image.open(io.BytesIO(response.content)).convert("RGB")
        print(f"[INFO] Downloaded image from {url}")
        print(f"[INFO] Image size: {img.size}")
        return img
    except Exception as e:
        print(f"[WARN] Download failed: {e}")
        return None


def create_synthetic_image():
    """Create a synthetic test image with a person-like shape as fallback."""
    print("[INFO] Creating synthetic test image...")
    img = Image.new("RGB", (800, 600), color=(200, 210, 220))
    pixels = img.load()
    # Draw a simple "person" shape (vertical oval for body, circle for head)
    cx, cy = 400, 300
    # Head
    for y in range(150, 250):
        for x in range(350, 450):
            if (x - 400) ** 2 + (y - 200) ** 2 <= 50 ** 2:
                pixels[x, y] = (60, 40, 30)
    # Body
    for y in range(250, 500):
        for x in range(360, 440):
            if ((x - 400) / 40) ** 2 + ((y - 375) / 125) ** 2 <= 1:
                pixels[x, y] = (80, 60, 50)
    # Arms
    for y in range(280, 400):
        for x in range(280, 360):
            if abs((x - 320) / 40 + (y - 340) / 60) < 1.5:
                pixels[x, y] = (70, 50, 40)
        for x in range(440, 520):
            if abs((x - 480) / 40 - (y - 340) / 60) < 1.5:
                pixels[x, y] = (70, 50, 40)
    print(f"[INFO] Synthetic image size: {img.size}")
    return img


def letterbox_resize(img, target_size=640):
    """
    Resize image to target_size x target_size maintaining aspect ratio,
    pad with gray (128, 128, 128).
    Returns: resized numpy array [1, 3, H, W], scale factor, padding offsets.
    """
    w, h = img.size
    scale = min(target_size / w, target_size / h)
    new_w = int(round(w * scale))
    new_h = int(round(h * scale))

    resized = img.resize((new_w, new_h), Image.BICUBIC)

    # Create gray canvas
    canvas = Image.new("RGB", (target_size, target_size), (128, 128, 128))
    # Paste resized image at center
    pad_left = (target_size - new_w) // 2
    pad_top = (target_size - new_h) // 2
    canvas.paste(resized, (pad_left, pad_top))

    # Convert to numpy [H, W, C] -> [C, H, W]
    arr = np.array(canvas, dtype=np.float32)
    arr = arr.transpose(2, 0, 1)  # HWC -> CHW

    # Normalize: divide by 255
    arr = arr / 255.0

    # Add batch dimension
    arr = np.expand_dims(arr, axis=0)  # [1, 3, 640, 640]

    return arr, scale, pad_left, pad_top


def run_inference(input_tensor):
    sess = ort.InferenceSession(MODEL_PATH)
    input_name = sess.get_inputs()[0].name
    outputs = sess.run(None, {input_name: input_tensor})
    return outputs[0]


def analyze_output(output):
    """
    output shape is [1, 84, 8400] for YOLOv8 detection.
    Layout: 4 bbox values + 80 class scores.
    """
    print("\n" + "=" * 60)
    print("ONNX MODEL OUTPUT ANALYSIS")
    print("=" * 60)

    print(f"\n[1] Output shape: {output.shape}")
    print(f"    Output dtype: {output.dtype}")

    # Verify layout: [1, 84, 8400]
    if output.shape == (1, 84, 8400):
        print("    Layout confirmed: [1, 84, 8400] (4 bbox + 80 classes, 8400 anchors)")
    elif output.shape == (1, 8400, 84):
        print("    Layout: [1, 8400, 84] - will transpose for analysis")
        output = output.transpose(0, 2, 1)
    else:
        print(f"    WARNING: Unexpected layout! Expected [1, 84, 8400] or [1, 8400, 84]")

    # Extract bbox and class scores
    # output[0] shape: [84, 8400]
    all_data = output[0]  # [84, 8400]
    bboxes = all_data[:4, :]  # [4, 8400] -> cx, cy, w, h
    class_scores = all_data[4:, :]  # [80, 8400]

    print(f"\n[2] Bbox portion shape: {bboxes.shape}")
    print(f"    Class scores portion shape: {class_scores.shape}")

    # First few raw values to verify layout
    print(f"\n[3] First few values of output[0, :, 0] (first anchor):")
    print(f"    First 10 values: {all_data[:10, 0]}")
    print(f"    Values 80-84: {all_data[80:84, 0] if all_data.shape[0] >= 84 else 'N/A'}")
    print(f"    -> First 4 should be bbox coords, rest should be class scores")

    # Statistics on class scores
    print(f"\n[4] Class Score Statistics (across all 80 classes x 8400 anchors):")
    print(f"    Min:   {class_scores.min():.6f}")
    print(f"    Max:   {class_scores.max():.6f}")
    print(f"    Mean:  {class_scores.mean():.6f}")
    print(f"    Std:   {class_scores.std():.6f}")

    # Threshold counts
    thresholds = [0.1, 0.2, 0.3, 0.35, 0.5, 0.8]
    print(f"\n[5] Score threshold counts:")
    for t in thresholds:
        count = np.sum(class_scores > t)
        print(f"    Scores > {t:.2f}: {count:>6} ({count / class_scores.size * 100:.4f}%)")

    # Top 20 scores and their class indices
    print(f"\n[6] Top 20 scores and their (class_index, anchor_index):")
    flat_scores = class_scores.flatten()
    top20_indices = np.argsort(flat_scores)[-20:][::-1]
    num_classes = class_scores.shape[0]
    print(f"    {'Rank':>4} | {'Score':>10} | {'Class':>5} | {'Anchor':>6}")
    print(f"    {'-'*4}-|-{'-'*10}-|-{'-'*5}-|-{'-'*6}")
    for rank, flat_idx in enumerate(top20_indices, 1):
        score = flat_scores[flat_idx]
        class_idx = flat_idx % num_classes
        anchor_idx = flat_idx // num_classes
        print(f"    {rank:>4} | {score:>10.6f} | {class_idx:>5} | {anchor_idx:>6}")

    # Scores > 0.35 with bbox coordinates
    print(f"\n[7] Detections with class score > 0.35:")
    mask = class_scores > 0.35
    if np.any(mask):
        # Get indices where mask is True
        class_indices, anchor_indices = np.where(mask)
        print(f"    Found {len(class_indices)} class score entries > 0.35")
        print(f"    {'Anchor':>6} | {'Class':>5} | {'Score':>10} | {'CX':>8} | {'CY':>8} | {'W':>8} | {'H':>8}")
        print(f"    {'-'*6}-|-{'-'*5}-|-{'-'*10}-|-{'-'*8}-|-{'-'*8}-|-{'-'*8}-|-{'-'*8}")
        for ci, ai in zip(class_indices, anchor_indices):
            score = class_scores[ci, ai]
            cx, cy, w, h = bboxes[:, ai]
            print(f"    {ai:>6} | {ci:>5} | {score:>10.6f} | {cx:>8.2f} | {cy:>8.2f} | {w:>8.2f} | {h:>8.2f}")
    else:
        print("    No class scores > 0.35 found.")

    # COCO class labels (for reference)
    COCO_NAMES = [
        'person', 'bicycle', 'car', 'motorcycle', 'airplane', 'bus', 'train', 'truck', 'boat',
        'traffic light', 'fire hydrant', 'stop sign', 'parking meter', 'bench', 'bird', 'cat',
        'dog', 'horse', 'sheep', 'cow', 'elephant', 'bear', 'zebra', 'giraffe', 'backpack',
        'umbrella', 'handbag', 'tie', 'suitcase', 'frisbee', 'skis', 'snowboard', 'sports ball',
        'kite', 'baseball bat', 'baseball glove', 'skateboard', 'surfboard', 'tennis racket',
        'bottle', 'wine glass', 'cup', 'fork', 'knife', 'spoon', 'bowl', 'banana', 'apple',
        'sandwich', 'orange', 'broccoli', 'carrot', 'hot dog', 'pizza', 'donut', 'cake', 'chair',
        'couch', 'potted plant', 'bed', 'dining table', 'toilet', 'tv', 'laptop', 'mouse',
        'remote', 'keyboard', 'cell phone', 'microwave', 'oven', 'toaster', 'sink', 'refrigerator',
        'book', 'clock', 'vase', 'scissors', 'teddy bear', 'hair drier', 'toothbrush'
    ]

    # Show top class per anchor for high-scoring anchors
    print(f"\n[8] Best class per anchor (anchor with max class score > 0.3):")
    max_scores_per_anchor = class_scores.max(axis=0)
    best_class_per_anchor = class_scores.argmax(axis=0)
    high_anchors = np.where(max_scores_per_anchor > 0.3)[0]
    if len(high_anchors) > 0:
        print(f"    {'Anchor':>6} | {'BestClass':>5} | {'ClassName':>15} | {'Score':>10} | {'CX':>8} | {'CY':>8} | {'W':>8} | {'H':>8}")
        print(f"    {'-'*6}-|-{'-'*5}-|-{'-'*15}-|-{'-'*10}-|-{'-'*8}-|-{'-'*8}-|-{'-'*8}-|-{'-'*8}")
        for ai in high_anchors[:30]:  # limit to first 30
            ci = best_class_per_anchor[ai]
            score = max_scores_per_anchor[ai]
            cx, cy, w, h = bboxes[:, ai]
            name = COCO_NAMES[ci] if ci < len(COCO_NAMES) else "N/A"
            print(f"    {ai:>6} | {ci:>5} | {name:>15} | {score:>10.6f} | {cx:>8.2f} | {cy:>8.2f} | {w:>8.2f} | {h:>8.2f}")
        if len(high_anchors) > 30:
            print(f"    ... and {len(high_anchors) - 30} more anchors")
    else:
        print("    No anchors with max class score > 0.3")

    print("\n" + "=" * 60)
    print("ANALYSIS COMPLETE")
    print("=" * 60)


def main():
    # Step 1: Get image
    img_path = r"F:/20260227/test_person_input.png"
    print(f"[INFO] Loading image from: {img_path}")
    img = Image.open(img_path).convert("RGB")
    print(f"[INFO] Loaded image size: {img.size}")

    # Step 2: Preprocess
    print("\n[INFO] Preprocessing with letterbox resize...")
    input_tensor, scale, pad_left, pad_top = letterbox_resize(img, INPUT_SIZE)
    print(f"[INFO] Input tensor shape: {input_tensor.shape}")
    print(f"[INFO] Scale: {scale:.4f}, Pad: ({pad_left}, {pad_top})")
    print(f"[INFO] Tensor value range: [{input_tensor.min():.4f}, {input_tensor.max():.4f}]")

    # Step 3: Run inference
    print("\n[INFO] Running ONNX inference...")
    output = run_inference(input_tensor)

    # Step 4: Analyze
    analyze_output(output)


if __name__ == "__main__":
    main()
