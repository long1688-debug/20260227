"""检查 YOLOv8 ONNX 模型的输入输出维度"""
import os
import sys

model_path = r"F:\20260227\tauri-app\models\yolov8n.onnx"

# 1. 检查文件存在及大小
print("=" * 50)
print("1. 模型文件基本信息")
print("=" * 50)
if os.path.exists(model_path):
    size_bytes = os.path.getsize(model_path)
    size_mb = size_bytes / (1024 * 1024)
    print(f"文件路径: {model_path}")
    print(f"文件存在: 是")
    print(f"文件大小: {size_bytes:,} 字节 ({size_mb:.2f} MB)")
else:
    print(f"文件不存在: {model_path}")
    sys.exit(1)

# 2. 加载模型并打印输入输出信息
print("\n" + "=" * 50)
print("2. 模型输入输出详细信息")
print("=" * 50)

try:
    import onnx
    print(f"onnx 库版本: {onnx.__version__}")
    
    model = onnx.load(model_path)
    
    # 获取输入
    print("\n【输入节点】")
    for i, input_tensor in enumerate(model.graph.input):
        tensor_type = input_tensor.type.tensor_type
        shape = []
        for dim in tensor_type.shape.dim:
            if dim.dim_value:
                shape.append(dim.dim_value)
            elif dim.dim_param:
                shape.append(dim.dim_param)
            else:
                shape.append("?")
        print(f"  输入 {i}:")
        print(f"    名称: {input_tensor.name}")
        print(f"    形状: {shape}")
        print(f"    数据类型: {onnx.TensorProto.DataType.Name(tensor_type.elem_type)}")
    
    # 获取输出
    print("\n【输出节点】")
    outputs_info = []
    for i, output_tensor in enumerate(model.graph.output):
        tensor_type = output_tensor.type.tensor_type
        shape = []
        for dim in tensor_type.shape.dim:
            if dim.dim_value:
                shape.append(dim.dim_value)
            elif dim.dim_param:
                shape.append(dim.dim_param)
            else:
                shape.append("?")
        print(f"  输出 {i}:")
        print(f"    名称: {output_tensor.name}")
        print(f"    形状: {shape}")
        print(f"    数据类型: {onnx.TensorProto.DataType.Name(tensor_type.elem_type)}")
        outputs_info.append({
            'name': output_tensor.name,
            'shape': shape,
            'type': onnx.TensorProto.DataType.Name(tensor_type.elem_type)
        })
    
    # 3. 检查输出维度是否为 YOLOv8 标准格式
    print("\n" + "=" * 50)
    print("3. YOLOv8 格式兼容性检查")
    print("=" * 50)
    
    if len(outputs_info) >= 1:
        main_output = outputs_info[0]
        shape = main_output['shape']
        
        print(f"主要输出形状: {shape}")
        
        # 尝试解析形状为数值
        numeric_shape = []
        for s in shape:
            if isinstance(s, int):
                numeric_shape.append(s)
            elif isinstance(s, str) and s.isdigit():
                numeric_shape.append(int(s))
            else:
                numeric_shape.append(None)
        
        # YOLOv8 检测模型标准输出: [1, 84, 8400]
        # 其中 84 = 4(bbox) + 80(COCO classes), 8400 = 80x80 + 40x40 + 20x20 (三个检测头的总anchor数)
        
        if len(numeric_shape) == 3:
            batch = numeric_shape[0]
            channels = numeric_shape[1]
            anchors = numeric_shape[2]
            
            print(f"\n维度解析:")
            print(f"  Batch size: {batch}")
            print(f"  Channels (特征维度): {channels}")
            print(f"  Anchors (锚点数): {anchors}")
            
            # 检测是否为标准 YOLOv8 检测输出
            if channels == 84 and anchors == 8400:
                print(f"\n[结果] 这是标准 YOLOv8 检测模型输出格式: [1, 84, 8400]")
                print(f"  - 84 = 4 (bbox: cx, cy, w, h) + 80 (COCO类别分数)")
                print(f"  - 8400 = 80x80 + 40x40 + 20x20 (P3/P4/P5 三个检测头的总格点数)")
                print(f"  - 注意: YOLOv8 输出**没有 objectness 分数**，直接用 80 个类别分数作为置信度")
            
            # 检测是否为 YOLOv8 pose 模型输出
            elif channels == 56 and anchors == 8400:
                print(f"\n[结果] 这是 YOLOv8-pose 姿态估计模型输出格式: [1, 56, 8400]")
                print(f"  - 56 = 4 (bbox) + 80 (类别分数, 其中 person 类) + 3x17 (关键点: x, y, visibility) = 4 + 1 + 51 = 56")
                print(f"  - 实际: 4(bbox) + 1(单类) + 51(17 keypoints * 3) = 56")
                print(f"  - 8400 = 80x80 + 40x40 + 20x20 (P3/P4/P5 三个检测头的总格点数)")
            
            # 其他可能的 YOLOv8 变体
            elif anchors == 8400:
                print(f"\n[结果] 检测到锚点数为 8400（标准 YOLOv8 架构），但特征维度为 {channels}，非标准检测/pose 维度")
                print(f"  - 可能的解释:")
                print(f"    * 自定义类别数: 4 + num_classes = {channels} => num_classes = {channels - 4}")
                print(f"    * 或其他特殊任务头")
            
            elif channels in [84, 56]:
                print(f"\n[结果] 特征维度 {channels} 符合标准，但锚点数 {anchors} 不是 8400")
                print(f"  - 可能是不同输入尺寸导出的模型（非 640x640）")
            
            else:
                print(f"\n[结果] 输出形状 [{batch}, {channels}, {anchors}] 不是标准 YOLOv8 格式")
                print(f"  标准格式参考:")
                print(f"    - 检测模型: [1, 84, 8400]")
                print(f"    - Pose 模型: [1, 56, 8400]")
        else:
            print(f"\n[结果] 输出维度为 {len(numeric_shape)} 维，不是预期的 3 维")
    else:
        print("模型没有输出节点，异常")

except Exception as e:
    print(f"加载模型时出错: {e}")
    import traceback
    traceback.print_exc()
    sys.exit(1)

print("\n" + "=" * 50)
print("检查完成")
print("=" * 50)
