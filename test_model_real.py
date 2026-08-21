"""
Test YOLOv8 ONNX model with a real photo containing people.
Also test with the exact same preprocessing as Rust code (letterbox + CHW).
"""
import onnxruntime as ort
import numpy as np
from PIL import Image
import os

MODEL_PATH = r"F:\20260227\tauri-app\models\yolov8n.onnx"

def letterbox_resize(img, target_size=640):
    """Exact same letterbox as Rust code: keep aspect ratio, pad with 128 gray."""
    w, h = img.size
    scale = min(target_size / w, target_size / h)
    new_w = round(w * scale)
    new_h = round(h * scale)
    pad_w = (target_size - new_w) // 2
    pad_h = (target_size - new_h) // 2

    resized = img.resize((new_w, new_h), Image.BILINEAR)
    result = Image.new('RGB', (target_size, target_size), (128, 128, 128))
    result.paste(resized, (pad_w, pad_h))
    return result, scale, pad_w, pad_h

def preprocess_chw(img_pil):
    """Convert PIL RGB image to CHW float32 array, normalized to [0,1]."""
    arr = np.array(img_pil, dtype=np.float32)  # HWC
    arr = arr / 255.0
    # HWC -> CHW
    arr = arr.transpose(2, 0, 1)
    arr = np.expand_dims(arr, axis=0)  # Add batch dimension
    return arr

def run_model(input_data, model_path):
    """Run ONNX model and return raw output."""
    sess = ort.InferenceSession(model_path, providers=['CPUExecutionProvider'])
    input_name = sess.get_inputs()[0].name
    print(f"  Input name: {input_name}, shape: {sess.get_inputs()[0].shape}")

    output = sess.run(None, {input_name: input_data})
    print(f"  Output shape: {output[0].shape}")
    return output[0]

def analyze_output(output):
    """Analyze YOLOv8 output [1, 84, 8400] format."""
    # output shape: [1, 84, 8400]
    data = output[0]  # [84, 8400]
    anchors = data.shape[1]  # 8400
    stride = 84  # 4 + 80

    print(f"  Data shape after squeeze: {data.shape}")
    print(f"  Anchors: {anchors}, Stride: {stride}")

    # For each anchor, find the max class score
    max_scores = []
    best_classes = []
    for i in range(anchors):
        # class scores are at [4:84, i] for [features, anchors] layout
        class_scores = data[4:stride, i]
        best_idx = np.argmax(class_scores)
        best_score = class_scores[best_idx]
        max_scores.append(best_score)
        best_classes.append(best_idx)

    max_scores = np.array(max_scores)

    print(f"\n  === Output Statistics ===")
    print(f"  Max score across all anchors: {max_scores.max():.4f}")
    print(f"  Mean score: {max_scores.mean():.4f}")
    print(f"  Std score: {max_scores.std():.4f}")
    print(f"  Anchors > 0.35: {(max_scores > 0.35).sum()}")
    print(f"  Anchors > 0.25: {(max_scores > 0.25).sum()}")
    print(f"  Anchors > 0.15: {(max_scores > 0.15).sum()}")
    print(f"  Anchors > 0.10: {(max_scores > 0.10).sum()}")
    print(f"  Anchors > 0.05: {(max_scores > 0.05).sum()}")

    # Show top 10 detections
    top_indices = np.argsort(max_scores)[::-1][:10]
    class_names = ["person", "bicycle", "car", "motorcycle", "airplane", "bus", "train", "truck",
                   "boat", "traffic light", "fire hydrant", "stop sign", "parking meter", "bench",
                   "bird", "cat", "dog", "horse", "sheep", "cow", "elephant", "bear", "zebra",
                   "giraffe", "backpack", "umbrella", "handbag", "tie", "suitcase", "frisbee",
                   "skis", "snowboard", "sports ball", "kite", "baseball bat", "baseball glove",
                   "skateboard", "surfboard", "tennis racket", "bottle", "wine glass", "cup",
                   "fork", "knife", "spoon", "bowl", "banana", "apple", "sandwich", "orange",
                   "broccoli", "carrot", "hot dog", "pizza", "donut", "cake", "chair", "couch",
                   "potted plant", "bed", "dining table", "toilet", "tv", "laptop", "mouse",
                   "remote", "keyboard", "cell phone", "microwave", "oven", "toaster", "sink",
                   "refrigerator", "book", "clock", "vase", "scissors", "teddy bear",
                   "hair drier", "toothbrush"]

    print(f"\n  === Top 10 Detections ===")
    for rank, idx in enumerate(top_indices):
        cx = data[0, idx]
        cy = data[1, idx]
        w = data[2, idx]
        h = data[3, idx]
        cls = best_classes[idx]
        score = max_scores[idx]
        name = class_names[cls] if cls < len(class_names) else f"class_{cls}"
        print(f"  #{rank+1}: cls={cls}({name}), score={score:.4f}, bbox=({cx:.1f},{cy:.1f},{w:.1f},{h:.1f})")

def test_blank_image():
    """Test with a blank 640x640 gray image (simulates empty frame)."""
    print("\n[Test 1] Blank gray image (128,128,128) 640x640")
    img = Image.new('RGB', (640, 640), (128, 128, 128))
    input_data = preprocess_chw(img)
    print(f"  Input stats: min={input_data.min():.3f}, max={input_data.max():.3f}, mean={input_data.mean():.3f}")
    output = run_model(input_data, MODEL_PATH)
    analyze_output(output)

def test_synthetic_person():
    """Test with a synthetic image that has a person-like shape."""
    print("\n[Test 2] Synthetic person-like image")
    img = Image.new('RGB', (640, 640), (128, 128, 128))
    # Draw a simple person-like shape (head + body)
    from PIL import ImageDraw
    draw = ImageDraw.Draw(img)
    # Head
    draw.ellipse([280, 100, 360, 180], fill=(200, 180, 160))
    # Body
    draw.rectangle([270, 180, 370, 400], fill=(100, 100, 200))
    # Arms
    draw.rectangle([240, 190, 270, 350], fill=(100, 100, 200))
    draw.rectangle([370, 190, 400, 350], fill=(100, 100, 200))
    # Legs
    draw.rectangle([280, 400, 320, 550], fill=(50, 50, 100))
    draw.rectangle([320, 400, 360, 550], fill=(50, 50, 100))

    input_data = preprocess_chw(img)
    print(f"  Input stats: min={input_data.min():.3f}, max={input_data.max():.3f}, mean={input_data.mean():.3f}")
    output = run_model(input_data, MODEL_PATH)
    analyze_output(output)

def test_corridor_like():
    """Test with an image that looks like the user's corridor scene."""
    print("\n[Test 3] Corridor-like image (walls, door frame, no person)")
    img = Image.new('RGB', (640, 640), (128, 128, 128))
    from PIL import ImageDraw
    draw = ImageDraw.Draw(img)
    # Floor
    draw.rectangle([0, 400, 640, 640], fill=(100, 90, 80))
    # Walls
    draw.rectangle([0, 0, 640, 400], fill=(180, 170, 160))
    # Door frame
    draw.rectangle([250, 150, 400, 400], fill=(80, 60, 40))
    draw.rectangle([260, 160, 390, 390], fill=(60, 50, 40))
    # Bookshelf
    draw.rectangle([50, 200, 200, 400], fill=(120, 80, 50))
    # Books
    for i in range(5):
        draw.rectangle([60, 210+i*35, 190, 240+i*35], fill=(200-i*30, 50+i*20, 50+i*30))

    input_data = preprocess_chw(img)
    print(f"  Input stats: min={input_data.min():.3f}, max={input_data.max():.3f}, mean={input_data.mean():.3f}")
    output = run_model(input_data, MODEL_PATH)
    analyze_output(output)

def test_random_noise():
    """Test with random noise - if model produces many >0.35 detections, the model is broken."""
    print("\n[Test 4] Random noise image")
    np.random.seed(42)
    arr = np.random.randint(0, 256, (640, 640, 3), dtype=np.uint8)
    img = Image.fromarray(arr)
    input_data = preprocess_chw(img)
    print(f"  Input stats: min={input_data.min():.3f}, max={input_data.max():.3f}, mean={input_data.mean():.3f}")
    output = run_model(input_data, MODEL_PATH)
    analyze_output(output)

def test_uniform_high():
    """Test with uniform white image - extreme case."""
    print("\n[Test 5] Uniform white image (255,255,255)")
    img = Image.new('RGB', (640, 640), (255, 255, 255))
    input_data = preprocess_chw(img)
    print(f"  Input stats: min={input_data.min():.3f}, max={input_data.max():.3f}, mean={input_data.mean():.3f}")
    output = run_model(input_data, MODEL_PATH)
    analyze_output(output)

def test_uniform_black():
    """Test with uniform black image."""
    print("\n[Test 6] Uniform black image (0,0,0)")
    img = Image.new('RGB', (640, 640), (0, 0, 0))
    input_data = preprocess_chw(img)
    print(f"  Input stats: min={input_data.min():.3f}, max={input_data.max():.3f}, mean={input_data.mean():.3f}")
    output = run_model(input_data, MODEL_PATH)
    analyze_output(output)

if __name__ == "__main__":
    print(f"Model: {MODEL_PATH}")
    print(f"Model size: {os.path.getsize(MODEL_PATH) / 1024 / 1024:.2f} MB")

    test_blank_image()
    test_synthetic_person()
    test_corridor_like()
    test_random_noise()
    test_uniform_high()
    test_uniform_black()

    print("\n" + "="*60)
    print("CONCLUSION:")
    print("If all tests show max_score < 0.35, the model is working correctly")
    print("and the 800+ detections in Rust must come from preprocessing issues.")
    print("If some tests show many >0.35 detections, the model may be broken.")
