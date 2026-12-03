<template>
  <el-dialog
    v-model="visible"
    title="添加信号源"
    fullscreen
    :close-on-click-modal="false"
    class="add-source-dialog-wrapper add-source-fullscreen"
    :z-index="2000"
    :modal="true"
    append-to-body
    @close="handleClose"
  >
    <div class="add-source-dialog">
      <!-- 信号源列表 -->
      <div class="source-list-section">
        <div class="source-list-header">
          <h4>已添加的信号源 ({{ sources.length }})</h4>
          <el-button
            type="info"
            size="small"
            @click="handleRefreshSources"
          >
            <el-icon><Refresh /></el-icon> 刷新
          </el-button>
        </div>
        <div class="source-list-in-dialog">
          <div
            v-if="sources.length === 0"
            class="source-list-empty"
          >
            <el-empty
              description="暂无信号源"
              :image-size="40"
            />
          </div>
          <div
            v-else
            class="source-list"
          >
            <div
              v-for="source in sources"
              :key="source.id"
              class="source-list-item"
            >
              <div class="source-item-content">
                <div class="source-item-info">
                  <span class="source-type-icon">{{ getSourceTypeIcon(source.type) }}</span>
                  <span class="source-name">{{ source.name }}</span>
                  <el-tag
                    :type="getSourceTypeTag(source.type)"
                    size="small"
                  >
                    {{ getSourceTypeLabel(source.type) }}
                  </el-tag>
                </div>
                <div class="source-item-status">
                  <span
                    class="status-dot"
                    :class="{ online: isSourceOnline(source) }"
                  />
                  <span class="status-text">{{ getSourceStatusLabel(source) }}</span>
                </div>
              </div>
              <div class="source-item-actions">
                <el-button
                  v-if="!source.addedToPreview"
                  type="primary"
                  size="small"
                  @click="handleAddToPreview(source)"
                >
                  <el-icon><VideoPlay /></el-icon> 添加到预览区域
                </el-button>
                <el-button
                  v-else
                  type="info"
                  size="small"
                  @click="handleRemoveFromPreview(source.id)"
                >
                  <el-icon><VideoPause /></el-icon> 从预览区域移除
                </el-button>
                <el-button
                  v-if="source.type === 'networkCamera'"
                  type="success"
                  size="small"
                  title="编辑摄像机信息"
                  @click="handleEditNetworkCamera(source)"
                >
                  <el-icon><Edit /></el-icon> 编辑
                </el-button>
                <el-button
                  type="warning"
                  size="small"
                  @click="handleRenameSource(source)"
                >
                  <el-icon><Edit /></el-icon> 重命名
                </el-button>
                <el-button
                  type="danger"
                  size="small"
                  @click="handleDeleteSource(source.id)"
                >
                  <el-icon><Delete /></el-icon> 删除
                </el-button>
              </div>
            </div>
          </div>
        </div>
      </div>

      <el-divider />

      <!-- 添加新信号源 -->
      <div class="add-source-section">
        <h4>添加新信号源</h4>

        <!-- 信号源类型选择 -->
        <div class="source-type-selector-grouped">
          <div
            v-for="group in sourceTypeGroups"
            :key="group.name"
            class="source-type-group"
          >
            <div class="group-items">
              <div
                v-for="type in group.types"
                :key="type.value"
                class="source-type-option"
                :class="{ active: form.type === type.value }"
                @click="form.type = type.value"
              >
                <span class="type-icon">{{ type.icon }}</span>
                <span class="type-label">{{ type.label }}</span>
              </div>
            </div>
          </div>
        </div>

        <!-- 信号源表单 -->
        <div class="source-form-container">
          <el-form
            ref="formRef"
            :model="form"
            :rules="rules"
            label-width="120px"
            label-position="top"
          >
            <!-- 本地设备（统一包含摄像头、采集卡、高拍仪） -->
            <template v-if="form.type === 'localDevice'">
              <!-- 设备类型选择 -->
              <el-form-item
                label="设备类型"
                prop="deviceCategory"
              >
                <el-select
                  v-model="form.deviceCategory"
                  placeholder="请选择设备类型"
                  style="width: 100%"
                  @change="handleDeviceCategoryChange"
                >
                  <el-option
                    label="USB摄像头"
                    value="camera"
                  />
                  <el-option
                    label="采集卡"
                    value="captureCard"
                  />
                  <el-option
                    label="高拍仪"
                    value="scanner"
                  />
                </el-select>
              </el-form-item>

              <!-- 设备选择 -->
              <el-form-item
                label="选择设备"
                prop="deviceId"
              >
                <el-select
                  v-model="form.deviceId"
                  placeholder="请选择设备"
                  style="width: 100%"
                  @change="handleLocalDeviceChange"
                >
                  <!-- USB摄像头 -->
                  <template v-if="form.deviceCategory === 'camera'">
                    <el-option
                      v-for="device in localDevices"
                      :key="device.deviceId"
                      :label="getCameraDeviceLabel(device)"
                      :value="device.deviceId"
                    >
                      <div class="device-option">
                        <span class="device-name">{{ device.label || device.deviceId }}</span>
                        <el-tag
                          size="small"
                          type="success"
                        >
                          USB
                        </el-tag>
                      </div>
                    </el-option>
                  </template>
                  <!-- 采集卡 -->
                  <template v-else-if="form.deviceCategory === 'captureCard'">
                    <el-option
                      v-for="device in captureDevices"
                      :key="device.id"
                      :label="getCaptureDeviceLabel(device)"
                      :value="device.id"
                    >
                      <div class="device-option">
                        <span class="device-name">{{ device.name }}</span>
                        <span class="device-info">
                          <el-tag
                            size="small"
                            type="info"
                          >{{ device.interface_type || '未知' }}</el-tag>
                          <span
                            v-if="device.resolution"
                            class="device-resolution"
                          >{{ device.resolution }}</span>
                        </span>
                      </div>
                    </el-option>
                  </template>
                  <!-- 高拍仪 -->
                  <template v-else-if="form.deviceCategory === 'scanner'">
                    <el-option
                      v-for="device in scannerDevices"
                      :key="device.id"
                      :label="getScannerDeviceLabel(device)"
                      :value="device.id"
                    >
                      <div class="device-option">
                        <span class="device-name">{{ device.name }}</span>
                        <span class="device-info">
                          <el-tag
                            size="small"
                            type="success"
                          >{{ device.interface_type || 'USB' }}</el-tag>
                          <span
                            v-if="device.resolution"
                            class="device-resolution"
                          >{{ device.resolution }}</span>
                        </span>
                      </div>
                    </el-option>
                  </template>
                </el-select>
              </el-form-item>

              <!-- 空状态提示 -->
              <div
                v-if="currentDevices.length === 0"
                class="empty-tip"
              >
                <el-icon><Warning /></el-icon>
                <span>未检测到{{ getDeviceCategoryLabel(form.deviceCategory) }}设备，请检查设备连接</span>
              </div>

              <!-- 采集卡专用配置 -->
              <template v-if="form.deviceCategory === 'captureCard'">
                <el-form-item
                  label="输入接口"
                  prop="inputInterface"
                >
                  <el-select
                    v-model="form.inputInterface"
                    placeholder="请选择输入接口"
                    style="width: 100%"
                  >
                    <el-option
                      label="HDMI"
                      value="hdmi"
                    />
                    <el-option
                      label="SDI"
                      value="sdi"
                    />
                    <el-option
                      label="DVI"
                      value="dvi"
                    />
                    <el-option
                      label="VGA"
                      value="vga"
                    />
                    <el-option
                      label="USB"
                      value="usb"
                    />
                  </el-select>
                </el-form-item>
                <el-form-item
                  label="分辨率"
                  prop="resolution"
                >
                  <el-select
                    v-model="form.resolution"
                    placeholder="请选择分辨率"
                    style="width: 100%"
                  >
                    <el-option
                      label="1920x1080 (1080p)"
                      value="1920x1080"
                    />
                    <el-option
                      label="1280x720 (720p)"
                      value="1280x720"
                    />
                    <el-option
                      label="3840x2160 (4K)"
                      value="3840x2160"
                    />
                    <el-option
                      label="自动检测"
                      value="auto"
                    />
                  </el-select>
                </el-form-item>
              </template>

              <!-- 高拍仪专用配置 -->
              <template v-if="form.deviceCategory === 'scanner'">
                <el-form-item
                  label="扫描模式"
                  prop="scanMode"
                >
                  <el-select
                    v-model="form.scanMode"
                    placeholder="请选择扫描模式"
                    style="width: 100%"
                  >
                    <el-option
                      label="单页扫描"
                      value="single"
                    />
                    <el-option
                      label="连续扫描"
                      value="continuous"
                    />
                    <el-option
                      label="自动对焦"
                      value="autofocus"
                    />
                  </el-select>
                </el-form-item>
                <el-form-item
                  label="图像增强"
                  prop="imageEnhance"
                >
                  <el-checkbox v-model="form.autoEnhance">
                    自动增强
                  </el-checkbox>
                  <el-checkbox v-model="form.autoCrop">
                    自动裁剪
                  </el-checkbox>
                </el-form-item>
              </template>

              <!-- 信号源名称 -->
              <el-form-item
                label="信号源名称"
                prop="name"
              >
                <el-input
                  v-model="form.name"
                  placeholder="留空则自动生成"
                />
              </el-form-item>
            </template>

            <!-- 网络摄像机 -->
            <template v-else-if="form.type === 'networkCamera'">
              <!-- 简化的扫描界面 -->
              <div class="simple-scan-container">
                <!-- 扫描模式选择 -->
                <div
                  class="scan-mode-selector"
                  style="margin-bottom: 15px;"
                >
                  <el-radio-group
                    v-model="scanMode"
                    size="default"
                  >
                    <el-radio-button value="auto">
                      🔍 自动扫描
                    </el-radio-button>
                    <el-radio-button value="cross_subnet">
                      跨网段扫描
                    </el-radio-button>
                  </el-radio-group>
                </div>

                <!-- 一键扫描区域 -->
                <div class="quick-scan-section">
                  <div class="scan-icon">
                    📷
                  </div>
                  <div class="scan-title">
                    发现网络摄像机
                  </div>
                  <div class="scan-description">
                    自动扫描局域网内的摄像机设备
                  </div>
                  <el-button
                    type="primary"
                    size="large"
                    :loading="isScanning"
                    class="quick-scan-btn"
                    @click="handleQuickScan"
                  >
                    <el-icon><Search /></el-icon> {{ isScanning ? '扫描中...' : '开始扫描' }}
                  </el-button>
                </div>

                <!-- 跨网段扫描配置 -->
                <div
                  v-if="scanMode === 'cross_subnet'"
                  class="cross-subnet-config"
                >
                  <el-alert
                    title="跨网段扫描说明"
                    type="info"
                    :closable="false"
                    class="mb-3"
                  >
                    <p style="margin: 8px 0;">
                      跨网段扫描可以探测其他网段的摄像机设备，需要：
                    </p>
                    <ul style="margin: 8px 0; padding-left: 20px;">
                      <li>网络路由可达（防火墙允许访问目标网段）</li>
                      <li>配置目标网段列表（CIDR格式，如 192.168.2.0/24）</li>
                    </ul>
                  </el-alert>

                  <el-form-item label="目标网段列表">
                    <el-input
                      v-model="crossSubnetList"
                      type="textarea"
                      :rows="3"
                      placeholder="每行一个网段，CIDR格式&#10;例如：&#10;192.168.2.0/24&#10;192.168.3.0/24&#10;10.0.1.0/24"
                    />
                  </el-form-item>

                  <el-form-item>
                    <el-button
                      size="small"
                      @click="loadExampleSubnets"
                    >
                      <el-icon><InfoFilled /></el-icon> 加载示例
                    </el-button>
                    <el-button
                      size="small"
                      @click="clearSubnets"
                    >
                      <el-icon><Delete /></el-icon> 清空
                    </el-button>
                  </el-form-item>
                </div>

        <!-- 扫描结果表格 -->
        <div
          v-if="discoveredCameras.length > 0"
          class="discovered-cameras-section"
        >
          <div class="section-header">
            <span>找到 {{ discoveredCameras.length }} 台设备</span>
            <el-button
              size="small"
              @click="clearScanResults"
            >
              清空
            </el-button>
          </div>
          <div class="discovered-cameras-table">
            <el-table
              :data="discoveredCameras"
              border
              highlight-current-row
              max-height="150"
              size="small"
              @row-click="selectDiscoveredCamera"
              @row-dblclick="handleDoubleClickCamera"
            >
                      <el-table-column
                        label="序号"
                        width="50"
                      >
                        <template #default="{ $index }">
                          {{ $index + 1 }}
                        </template>
                      </el-table-column>
                      <el-table-column
                        label="IP地址"
                        prop="address"
                        min-width="120"
                      >
                        <template #default="{ row }">
                          <el-input
                            v-if="editingCamera?.address === row.address"
                            ref="editInput"
                            v-model="editingCamera.address"
                            size="mini"
                            @blur="saveCameraEdit"
                            @keyup.enter="saveCameraEdit"
                          />
                          <span v-else>{{ row.address }}</span>
                        </template>
                      </el-table-column>
                      <el-table-column
                        label="MAC地址"
                        prop="mac"
                        width="140"
                      >
                        <template #default="{ row }">
                          {{ row.mac || '-' }}
                        </template>
                      </el-table-column>
                      <el-table-column
                        label="设备名称"
                        prop="name"
                        width="120"
                      >
                        <template #default="{ row }">
                          {{ row.name || '未知设备' }}
                        </template>
                      </el-table-column>
                      <el-table-column
                        label="设备型号"
                        prop="model"
                        width="120"
                      >
                        <template #default="{ row }">
                          {{ row.model || '-' }}
                        </template>
                      </el-table-column>
                      <el-table-column
                        label="协议类型"
                        width="100"
                      >
                        <template #default="{ row }">
                          <el-tag :type="getProtocolType(row)" size="mini">
                            {{ row.protocol || '未知' }}
                          </el-tag>
                        </template>
                      </el-table-column>
                      <el-table-column
                        label="端口"
                        width="60"
                      >
                        <template #default="{ row }">
                          {{ row.port || '-' }}
                        </template>
                      </el-table-column>
                      <el-table-column
                        label="操作"
                        width="140"
                      >
                        <template #default="{ row }">
                          <el-button
                            size="mini"
                            @click.stop="openEditDialog(row)"
                          >
                            <el-icon><Edit /></el-icon> 编辑
                          </el-button>
                          <el-button
                            type="primary"
                            size="mini"
                            @click.stop="confirmAddCamera(row)"
                          >
                            添加
                          </el-button>
                        </template>
                      </el-table-column>
                    </el-table>
                  </div>
                </div>

                <!-- 手动添加入口 -->
                <div class="manual-add-section">
                  <span>找不到摄像机？</span>
                  <el-button
                    size="small"
                    @click="showManualInput = !showManualInput"
                  >
                    {{ showManualInput ? '收起' : '手动输入' }}
                  </el-button>
                </div>

                <!-- 手动输入表单（可折叠） -->
                <div
                  v-if="showManualInput"
                  class="manual-input-form"
                >
                  <el-divider />
                  <el-form-item
                    label="协议类型"
                    prop="protocol"
                  >
                    <el-select
                      v-model="form.protocol"
                      placeholder="请选择协议"
                      style="width: 100%"
                    >
                      <el-option
                        label="RTSP"
                        value="rtsp"
                      />
                      <el-option
                        label="RTMP"
                        value="rtmp"
                      />
                      <el-option
                        label="HLS"
                        value="hls"
                      />
                      <el-option
                        label="HTTP-FLV"
                        value="http-flv"
                      />
                      <el-option
                        label="ONVIF"
                        value="onvif"
                      />
                    </el-select>
                  </el-form-item>

                  <!-- ONVIF设备服务地址 -->
                  <el-form-item
                    v-if="form.protocol === 'onvif'"
                    label="IP地址"
                    prop="cameraIp"
                  >
                    <el-input
                      v-model="form.cameraIp"
                      placeholder="例如：192.168.1.118"
                    >
                      <template #prepend>
                        IP
                      </template>
                    </el-input>
                  </el-form-item>

                  <!--  新增：品牌选择 -->
                  <el-form-item
                    v-if="form.protocol === 'onvif'"
                    label="摄像头品牌"
                  >
                    <el-select
                      v-model="form.brand"
                      placeholder="自动识别（可选）"
                      style="width: 100%"
                      clearable
                    >
                      <el-option
                        label="自动识别"
                        value=""
                      />
                      <!-- 🚫 品牌选项已删除，强制使用 ONVIF 协议获取真实 RTSP 地址 -->
                      <el-option
                        label="雄迈 (Xiongmai)"
                        value="xiongmai"
                      />
                      <el-option
                        label="TP-Link"
                        value="tplink"
                      />
                      <el-option
                        label="其他/未知"
                        value="generic"
                      />
                    </el-select>
                    <div class="form-tip text-sm text-gray-500 mt-1">
                      选择品牌可提高 RTSP 地址获取成功率
                    </div>
                  </el-form-item>

                  <el-form-item
                    v-if="form.protocol === 'onvif'"
                    label="ONVIF端口"
                    prop="onvifPort"
                  >
                    <el-input-number
                      v-model="form.onvifPort"
                      :min="1"
                      :max="65535"
                      :step="1"
                      placeholder="2000"
                      style="width: 100%"
                    />
                    <div class="form-tip text-sm text-gray-500 mt-1">
                      常见端口：80, 8000, 8080, 8899
                    </div>
                  </el-form-item>

                  <!-- ONVIF服务地址（可选，用于手动指定） -->
                  <el-form-item
                    v-if="form.protocol === 'onvif'"
                    label="ONVIF服务地址"
                    prop="onvifUrl"
                  >
                    <el-input
                      v-model="form.onvifUrl"
                      placeholder="例如：http://192.168.1.118:80/onvif/device_service（可选）"
                    >
                      <template #prepend>
                        ONVIF
                      </template>
                      <template #append>
                        <el-button
                          title="复制示例格式"
                          @click="copyOnvifExample"
                        >
                          <el-icon><DocumentCopy /></el-icon>
                        </el-button>
                      </template>
                    </el-input>
                    <div class="onvif-examples mt-2">
                      <div class="example-label mb-1 text-sm text-gray-600">
                        常见ONVIF格式：
                      </div>
                      <el-button-group size="small">
                        <el-button @click="setOnvifExample('default')">
                          默认格式
                        </el-button>
                      </el-button-group>
                    </div>
                  </el-form-item>

                  <!-- ONVIF获取流地址按钮 -->
                  <el-form-item
                    v-if="form.protocol === 'onvif'"
                    label="获取流地址"
                  >
                    <div class="flex gap-2">
                      <el-button
                        type="primary"
                        :loading="fetchingOnvifStream"
                        :disabled="!form.cameraIp || !form.username || !form.password"
                        @click="fetchOnvifStreamUrl"
                      >
                        <el-icon><VideoPlay /></el-icon>
                        {{ fetchingOnvifStream ? '正在获取...' : '自动获取RTSP地址' }}
                      </el-button>
                      <el-button
                        type="success"
                        :loading="detectingOnvifServices"
                        :disabled="!form.cameraIp || !form.username || !form.password"
                        @click="detectOnvifServices"
                      >
                        <el-icon><Search /></el-icon>
                        {{ detectingOnvifServices ? '检测中...' : '高级检测' }}
                      </el-button>
                    </div>
                    <div class="form-tip text-sm text-gray-500 mt-1">
                      点击按钮通过ONVIF协议自动从摄像机获取RTSP流地址，或使用"高级检测"查看完整的服务路径信息
                    </div>
                  </el-form-item>

                  <el-form-item
                    label="流媒体地址"
                    prop="streamUrl"
                  >
                    <el-input
                      v-model="form.streamUrl"
                      placeholder="例如：rtsp://192.168.1.100:554/stream"
                    />

                    <!-- RTSP URL 模板选择器 -->
                    <div
                      v-if="form.protocol === 'rtsp'"
                      class="rtsp-url-templates mt-2"
                    >
                      <!-- 🚫 品牌模板按钮已删除，强制使用 ONVIF 协议获取真实 RTSP 地址 -->
                    </div>
                  </el-form-item>

                  <el-form-item
                    label="认证"
                    prop="needAuth"
                  >
                    <el-checkbox v-model="form.needAuth">
                      需要认证
                    </el-checkbox>
                  </el-form-item>

                  <el-form-item
                    v-if="form.needAuth"
                    label="用户名"
                    prop="username"
                  >
                    <el-input
                      v-model="form.username"
                      placeholder="请输入用户名"
                    />
                  </el-form-item>

                  <el-form-item
                    v-if="form.needAuth"
                    label="密码"
                    prop="password"
                  >
                    <el-input
                      v-model="form.password"
                      type="password"
                      show-password
                      placeholder="请输入密码"
                    />
                  </el-form-item>

                  <!-- IP修改提示 -->
                  <el-alert
                    v-if="selectedCamera && form.protocol === 'rtsp'"
                    title="提示：如需修改IP地址，请直接在流媒体地址中编辑"
                    type="info"
                    show-icon
                    :closable="false"
                    class="mb-3"
                  />

                  <!-- 认证信息提示 -->
                  <el-alert
                    v-if="form.needAuth && !form.username"
                    title="警告：需要认证但未填写用户名和密码"
                    type="warning"
                    show-icon
                    :closable="false"
                    class="mb-3"
                  />
                  <el-form-item
                    label="信号源名称"
                    prop="name"
                  >
                    <el-input
                      v-model="form.name"
                      placeholder="留空则自动生成"
                    />
                  </el-form-item>
                </div> <!-- 关闭手动输入表单 -->
              </div> <!-- 关闭simple-scan-container -->
            </template>
          </el-form>
        </div>
      </div>
    </div>

    <!-- 摄像机编辑对话框 -->
    <el-dialog
      v-model="showEditDialog"
      title="编辑摄像机"
      width="700px"
      :close-on-click-modal="false"
      class="add-source-dialog-wrapper"
    >
      <el-form
        :model="editingCameraData"
        label-width="100px"
        class="edit-camera-form"
      >
        <el-form-item
          label="协议类型"
          prop="protocol"
        >
          <el-select
            v-model="editingCameraData.protocol"
            placeholder="请选择协议"
            style="width: 100%"
          >
            <el-option
              label="RTSP - 实时流"
              value="rtsp"
            />
            <el-option
              label="ONVIF - 标准协议"
              value="onvif"
            />
            <!-- 🚫 品牌选项已删除，强制使用 ONVIF 协议获取真实 RTSP 地址 -->
          </el-select>
        </el-form-item>
        <el-form-item
          label="IP地址"
          prop="address"
        >
          <el-input
            v-model="editingCameraData.address"
            placeholder="例如：192.168.1.100"
            @input="handleIpChange"
          />
        </el-form-item>
        <el-form-item
          label="流地址"
          prop="streamUrl"
        >
          <!-- 🎯 流地址类型选择 -->
          <div v-if="editingCameraData.protocol === 'onvif'" class="stream-url-type-selector">
            <el-radio-group v-model="streamUrlType">
              <el-radio label="onvif">ONVIF 设备服务地址</el-radio>
              <el-radio label="rtsp">RTSP 流地址</el-radio>
            </el-radio-group>
          </div>
          <el-input
            v-model="editingCameraData.streamUrl"
            :placeholder="getStreamUrlPlaceholder"
          />
          <div class="form-tip text-gray-500 text-xs mt-1">
            {{ getStreamUrlTip }}
          </div>
        </el-form-item>
        <el-form-item
          label="需要认证"
          prop="needAuth"
        >
          <el-switch
            v-model="editingCameraData.needAuth"
            :disabled="editingCameraData.protocol === 'rtsp'"
          />
          <span
            v-if="editingCameraData.protocol === 'rtsp'"
            class="auth-hint"
          >
            RTSP认证在添加时设置
          </span>
          <span
            v-if="editingCameraData.protocol === 'onvif'"
            class="auth-hint"
          >
            ONVIF通常需要认证
          </span>
        </el-form-item>
        <template v-if="editingCameraData.needAuth">
          <el-form-item
            label="用户名"
            prop="username"
          >
            <el-input
              v-model="editingCameraData.username"
              placeholder="默认：admin"
            />
          </el-form-item>
          <el-form-item
            label="密码"
            prop="password"
          >
            <el-input
              v-model="editingCameraData.password"
              type="password"
              show-password
              placeholder="请输入密码"
            />
          </el-form-item>
        </template>

        <!-- 🎯 新增：摄像机参数设置 -->
        <el-divider>摄像机参数设置</el-divider>

        <!-- 测试连接按钮 -->
        <el-form-item>
          <el-button
            type="success"
            size="small"
            :loading="testingCameraConnection"
            @click="testCameraConnection"
          >
            <el-icon><VideoPlay /></el-icon>
            {{ testingCameraConnection ? '测试中...' : '测试连接' }}
          </el-button>
          <el-button
            type="primary"
            size="small"
            :disabled="!editingCameraData.address"
            @click="applyCameraParams"
          >
            <el-icon><Setting /></el-icon>
            应用参数到摄像机
          </el-button>
          <span
            v-if="connectionTestResult"
            class="text-xs"
            :style="{
              color: connectionTestResult.success ? '#67c23a' : '#f56c6c'
            }"
          >
            {{ connectionTestResult.message }}
          </span>
        </el-form-item>

        <el-form-item
          label="分辨率"
          prop="resolution"
        >
          <el-select
            v-model="editingCameraData.resolution"
            placeholder="自动"
            style="width: 100%"
            clearable
          >
            <el-option
              label="自动"
              value=""
            />
            <el-option
              label="720P (1280×720)"
              value="1280x720"
            />
            <el-option
              label="1080P (1920×1080)"
              value="1920x1080"
            />
            <el-option
              label="2K (2560×1440)"
              value="2560x1440"
            />
            <el-option
              label="4K (3840×2160)"
              value="3840x2160"
            />
          </el-select>
        </el-form-item>
        <el-form-item
          label="码率"
          prop="bitrate"
        >
          <el-select
            v-model="editingCameraData.bitrate"
            placeholder="自动"
            style="width: 100%"
            clearable
          >
            <el-option
              label="自动"
              value=""
            />
            <el-option
              label="128Kbps"
              value="128"
            />
            <el-option
              label="256Kbps"
              value="256"
            />
            <el-option
              label="512Kbps"
              value="512"
            />
            <el-option
              label="1Mbps"
              value="1024"
            />
            <el-option
              label="2Mbps"
              value="2048"
            />
            <el-option
              label="4Mbps"
              value="4096"
            />
            <el-option
              label="8Mbps"
              value="8192"
            />
          </el-select>
        </el-form-item>
        <el-form-item
          label="帧率"
          prop="frameRate"
        >
          <el-select
            v-model="editingCameraData.frameRate"
            placeholder="自动"
            style="width: 100%"
            clearable
          >
            <el-option
              label="自动"
              value=""
            />
            <el-option
              label="15 FPS"
              value="15"
            />
            <el-option
              label="20 FPS"
              value="20"
            />
            <el-option
              label="25 FPS"
              value="25"
            />
            <el-option
              label="30 FPS"
              value="30"
            />
            <el-option
              label="60 FPS"
              value="60"
            />
          </el-select>
        </el-form-item>
        <el-form-item
          label="码流类型"
          prop="streamType"
        >
          <el-select
            v-model="editingCameraData.streamType"
            placeholder="主码流"
            style="width: 100%"
            clearable
          >
            <el-option
              label="主码流（高清）"
              value="main"
            />
            <el-option
              label="子码流（标清）"
              value="sub"
            />
            <el-option
              label="第三码流"
              value="third"
            />
          </el-select>
        </el-form-item>
        <el-form-item
          label="视频编码"
          prop="videoCodec"
        >
          <el-select
            v-model="editingCameraData.videoCodec"
            placeholder="自动"
            style="width: 100%"
            clearable
          >
            <el-option
              label="自动"
              value=""
            />
            <el-option
              label="H.264"
              value="H.264"
            />
            <el-option
              label="H.265"
              value="H.265"
            />
            <el-option
              label="MJPEG"
              value="MJPEG"
            />
          </el-select>
        </el-form-item>
        <el-form-item
          label="音频"
          prop="audioEnable"
        >
          <el-switch
            v-model="editingCameraData.audioEnable"
          />
        </el-form-item>
      </el-form>

      <!-- 🎯 ONVIF 设备信息区域 -->
      <el-divider v-if="editingCameraData.protocol === 'onvif'">ONVIF 设备信息</el-divider>
      <div v-if="editingCameraData.protocol === 'onvif'" class="onvif-device-section">
        <el-button
          type="success"
          size="small"
          :loading="fetchingDeviceInfo"
          @click="fetchOnvifDeviceInfo"
        >
          <el-icon><Search /></el-icon>
          获取摄像机参数
        </el-button>
        <el-button
          type="warning"
          size="small"
          :loading="applyingDeviceInfo"
          @click="applyOnvifDeviceInfo"
          :disabled="!editingCameraData.deviceInfo"
        >
          <el-icon><Setting /></el-icon>
          应用参数到摄像机
        </el-button>

        <!-- 设备信息显示 -->
        <div v-if="editingCameraData.deviceInfo" class="device-info-card">
          <el-card shadow="hover">
            <template #header>
              <div class="card-header">
                <span>📷 设备信息</span>
                <el-tag type="success" size="small">已获取</el-tag>
              </div>
            </template>
            <el-descriptions :column="2" border>
              <el-descriptions-item label="制造商">
                {{ editingCameraData.deviceInfo.manufacturer || '-' }}
              </el-descriptions-item>
              <el-descriptions-item label="型号">
                {{ editingCameraData.deviceInfo.model || '-' }}
              </el-descriptions-item>
              <el-descriptions-item label="固件版本">
                {{ editingCameraData.deviceInfo.firmware_version || '-' }}
              </el-descriptions-item>
              <el-descriptions-item label="序列号">
                {{ editingCameraData.deviceInfo.serial_number || '-' }}
              </el-descriptions-item>
            </el-descriptions>
          </el-card>
        </div>

        <!-- 提示信息 -->
        <el-alert
          v-if="!editingCameraData.deviceInfo && !fetchingDeviceInfo"
          type="info"
          :closable="false"
          show-icon
        >
          <template #default>
            点击"获取摄像机参数"按钮，通过 ONVIF 协议获取摄像机的真实参数（分辨率、码率、帧率等）
          </template>
        </el-alert>
      </div>
    </el-dialog>

    <!-- 🎯 ONVIF 检测结果对话框 -->
    <el-dialog
      v-model="showOnvifDetectionResult"
      title="ONVIF 服务路径检测结果"
      width="900px"
      :close-on-click-modal="false"
    >
      <div
        v-if="onvifDetectionResult"
        class="onvif-detection-result"
      >
        <!-- 🎯 设备信息 -->
        <el-card
          v-if="onvifDetectionResult.device_info"
          class="mb-4"
          shadow="hover"
        >
          <template #header>
            <div class="card-header">
              <span>📷 设备信息 (GetDeviceInfo)</span>
              <el-tag
                type="success"
                size="small"
              >
                ✓ 验证成功
              </el-tag>
            </div>
          </template>
          <el-descriptions
            :column="3"
            border
          >
            <el-descriptions-item label="制造商">
              {{ onvifDetectionResult.device_info.manufacturer }}
            </el-descriptions-item>
            <el-descriptions-item label="型号">
              {{ onvifDetectionResult.device_info.model }}
            </el-descriptions-item>
            <el-descriptions-item label="固件版本">
              {{ onvifDetectionResult.device_info.firmware_version }}
            </el-descriptions-item>
            <el-descriptions-item
              label="序列号"
              :span="2"
            >
              {{ onvifDetectionResult.device_info.serial_number }}
            </el-descriptions-item>
            <el-descriptions-item label="硬件ID">
              {{ onvifDetectionResult.device_info.hardware_id }}
            </el-descriptions-item>
          </el-descriptions>
        </el-card>

        <!-- 设备基本信息 -->
        <el-card
          class="mb-4"
          shadow="hover"
        >
          <template #header>
            <div class="card-header">
              <span>📷 设备信息</span>
            </div>
          </template>
          <el-descriptions
            :column="2"
            border
          >
            <el-descriptions-item label="IP地址">
              {{ onvifDetectionResult.ip }}
            </el-descriptions-item>
            <el-descriptions-item label="端口">
              {{ onvifDetectionResult.port }}
            </el-descriptions-item>
            <el-descriptions-item label="设备服务URL">
              <el-tag
                v-if="onvifDetectionResult.device_service_url"
                type="success"
                size="small"
              >
                {{ onvifDetectionResult.device_service_url }}
              </el-tag>
              <el-tag
                v-else
                type="info"
                size="small"
              >
                未找到
              </el-tag>
            </el-descriptions-item>
            <el-descriptions-item label="媒体服务URL">
              <el-tag
                v-if="onvifDetectionResult.media_service_url"
                type="success"
                size="small"
              >
                {{ onvifDetectionResult.media_service_url }}
              </el-tag>
              <el-tag
                v-else
                type="info"
                size="small"
              >
                未找到
              </el-tag>
            </el-descriptions-item>
          </el-descriptions>
        </el-card>

        <!-- 推荐配置 -->
        <el-card
          class="mb-4"
          shadow="hover"
        >
          <template #header>
            <div class="card-header">
              <span>✨ 推荐配置</span>
              <el-tag
                :type="onvifDetectionResult.recommended_config.confidence === 'high' ? 'success' :
                  onvifDetectionResult.recommended_config.confidence === 'medium' ? 'warning' : 'danger'"
                size="small"
              >
                置信度: {{ onvifDetectionResult.recommended_config.confidence }}
              </el-tag>
            </div>
          </template>
          <el-descriptions
            :column="2"
            border
          >
            <el-descriptions-item label="设备服务路径">
              <code>{{ onvifDetectionResult.recommended_config.device_service_path }}</code>
            </el-descriptions-item>
            <el-descriptions-item label="媒体服务路径">
              <code>{{ onvifDetectionResult.recommended_config.media_service_path }}</code>
            </el-descriptions-item>
            <el-descriptions-item label="Profile Token">
              <code>{{ onvifDetectionResult.recommended_config.profile_token }}</code>
            </el-descriptions-item>
            <el-descriptions-item
              label="RTSP流地址"
              :span="2"
            >
              <el-tag
                v-if="onvifDetectionResult.rtsp_stream_url"
                type="success"
              >
                {{ onvifDetectionResult.rtsp_stream_url }}
              </el-tag>
              <span
                v-else
                class="text-gray-400"
              >未获取到</span>
            </el-descriptions-item>
          </el-descriptions>
        </el-card>

        <!-- 服务路径测试结果 -->
        <el-card shadow="hover">
          <template #header>
            <div class="card-header">
              <span>🔍 服务路径测试 (共 {{ onvifDetectionResult.service_tests.length }} 个)</span>
              <div class="test-summary">
                <el-tag
                  type="success"
                  size="small"
                  class="mr-2"
                >
                  成功: {{ onvifDetectionResult.service_tests.filter(t => t.status === 'success').length }}
                </el-tag>
                <el-tag
                  type="danger"
                  size="small"
                  class="mr-2"
                >
                  失败: {{ onvifDetectionResult.service_tests.filter(t => t.status === 'failed').length }}
                </el-tag>
                <el-tag
                  type="warning"
                  size="small"
                >
                  超时: {{ onvifDetectionResult.service_tests.filter(t => t.status === 'timeout').length }}
                </el-tag>
              </div>
            </div>
          </template>

          <el-table
            :data="onvifDetectionResult.service_tests"
            max-height="200"
            style="width: 100%"
            size="small"
          >
            <el-table-column
              prop="path"
              label="路径"
              min-width="150"
            >
              <template #default="{ row }">
                <code class="text-xs">{{ row.path }}</code>
              </template>
            </el-table-column>
            <el-table-column
              prop="protocol"
              label="协议"
              width="60"
            >
              <template #default="{ row }">
                <el-tag size="mini">
                  {{ row.protocol }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column
              prop="status"
              label="状态"
              width="80"
            >
              <template #default="{ row }">
                <el-tag
                  :type="row.status === 'success' ? 'success' :
                    row.status === 'timeout' ? 'warning' : 'danger'"
                  size="mini"
                >
                  {{ row.status === 'success' ? '成功' : row.status === 'timeout' ? '超时' : '失败' }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column
              prop="status_code"
              label="状态码"
              width="80"
            >
              <template #default="{ row }">
                <span
                  v-if="row.status_code"
                  class="text-sm"
                >{{ row.status_code }}</span>
                <span
                  v-else
                  class="text-gray-400"
                >-</span>
              </template>
            </el-table-column>
            <el-table-column
              prop="response_time_ms"
              label="响应时间"
              width="100"
            >
              <template #default="{ row }">
                <span class="text-sm">{{ row.response_time_ms }}ms</span>
              </template>
            </el-table-column>
            <el-table-column
              prop="is_device_service"
              label="类型"
              width="100"
            >
              <template #default="{ row }">
                <el-tag
                  :type="row.is_device_service ? 'primary' : 'success'"
                  size="mini"
                >
                  {{ row.is_device_service ? '设备服务' : '媒体服务' }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column
              prop="error_message"
              label="错误信息"
              min-width="120"
            >
              <template #default="{ row }">
                <span
                  v-if="row.error_message"
                  class="text-xs text-red-500"
                >
                  {{ row.error_message.substring(0, 50) }}...
                </span>
                <span
                  v-else
                  class="text-green-500"
                >✓</span>
              </template>
            </el-table-column>
          </el-table>
        </el-card>

        <!-- Profile 列表 -->
        <el-card
          v-if="onvifDetectionResult.profiles && onvifDetectionResult.profiles.length > 0"
          class="mt-4"
          shadow="hover"
        >
          <template #header>
            <div class="card-header">
              <span>📋 Profiles (共 {{ onvifDetectionResult.profiles.length }} 个)</span>
            </div>
          </template>
          <div class="profile-list">
            <el-tag
              v-for="(profile, index) in onvifDetectionResult.profiles"
              :key="index"
              class="mr-2 mb-2"
              :type="index === 0 ? 'success' : 'info'"
            >
              {{ profile }}
            </el-tag>
          </div>
        </el-card>
      </div>

      <template #footer>
        <el-button @click="showOnvifDetectionResult = false">
          关闭
        </el-button>
        <el-button
          type="primary"
          :disabled="!onvifDetectionResult || !onvifDetectionResult.rtsp_stream_url"
          @click="applyRecommendedConfig"
        >
          应用推荐配置
        </el-button>
      </template>
    </el-dialog>

    <template #footer>
      <el-form-item>
        <el-button
          type="primary"
          :loading="submitting"
          @click="handleSubmit"
        >
          确定
        </el-button>
        <el-button @click="handleClose">
          取消
        </el-button>

        <!-- 测试按钮 -->
        <el-button
          v-if="form.protocol === 'rtsp' && form.streamUrl"
          type="success"
          :loading="testingStream"
          class="ml-2"
          @click="testRtspStream"
        >
          测试连接
        </el-button>
      </el-form-item>
    </template>
  </el-dialog>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import { Refresh, VideoPlay, VideoPause, Edit, Delete, Warning, Search, InfoFilled, DocumentCopy, Grid, Setting } from '@element-plus/icons-vue';
import { SOURCE_TYPE_OPTIONS, SOURCE_TYPE_GROUPS, getSourceTypeIcon, getSourceTypeLabel, getSourceTypeTag } from '@/constants/sourceTypes';
import { ElMessage } from 'element-plus';
import { normalizeDiscoveredCamera } from '@/types/camera.js';
import { useSourceStore } from '@/stores/sourceStore';

const sourceStore = useSourceStore();

// ==================== Props & Emits ====================

const props = defineProps({
  modelValue: {
    type: Boolean,
    required: true
  },
  sources: {
    type: Array,
    default: () => []
  },
  localDevices: {
    type: Array,
    default: () => []
  },
  captureDevices: {
    type: Array,
    default: () => []
  },
  scannerDevices: {
    type: Array,
    default: () => []
  }
});

const emit = defineEmits([
  'update:modelValue',
  'refresh-sources',
  'add-to-preview',
  'remove-from-preview',
  'rename-source',
  'delete-source',
  'submit-source-form',
  'update-network-camera'
]);

/**
 * 清理 URL 中的反引号和多余空格
 */
function cleanUrl(url) {
  if (!url) {return url;}
  return url.trim().replace(/^`\s*/, '').replace(/\s*`$/, '');
}

/**
 * 判断信号源是否真实在线
 * 网络摄像机的 status 在创建时就被写成 online，不能作为在线依据，
 * 必须以 connectionStatus / 流状态为准
 */
function isSourceOnline(source) {
  if (!source) {return false;}
  if (source.type === 'networkCamera') {
    if (source.connectionStatus) {
      return source.connectionStatus === 'connected' && !source.loading;
    }
    const streamStatus = sourceStore.sourceStreamStatus[source.id];
    return streamStatus === 'connected';
  }
  return source.status === 'online';
}

/**
 * 信号源状态文案：离线 / 连接中 / 在线 / 连接失败
 */
function getSourceStatusLabel(source) {
  if (source?.type === 'networkCamera' && source.connectionStatus) {
    if (source.loading || source.connectionStatus === 'connecting') {return '连接中';}
    if (source.connectionStatus === 'failed') {return '连接失败';}
  }
  return isSourceOnline(source) ? '在线' : '离线';
}

/**
 * 🎯 阶段2新增：根据摄像机设备信息智能推荐RTSP URL
 * @param {Object} camera - 标准化后的 CameraDevice
 * @returns {string} 推荐的RTSP URL
 */
function getSuggestedRtspUrl(camera) {
  const port = camera.port || 554;
  const ip = camera.address;

  const manufacturer = (camera.manufacturer || '').toLowerCase();

  if (manufacturer.includes('hik')) {
    return `rtsp://${ip}:${port}/h264/ch1/main/av_stream`;
  } else if (manufacturer.includes('dahua')) {
    return `rtsp://${ip}:${port}/cam/realmonitor?channel=1&subtype=0`;
  } else if (manufacturer.includes('tiandy')) {
    return `rtsp://${ip}:${port}/live/ch1`;
  } else if (manufacturer.includes('axis')) {
    return `rtsp://${ip}:${port}/axis-media/media.amp`;
  } else if (port === 8899) {
    return `rtsp://${ip}:554/cam/realmonitor?channel=1&subtype=0`;
  }
    return `rtsp://${ip}:${port}/h264/ch1/main/av_stream`;

}

// ==================== State ====================

const visible = computed({
  get: () => props.modelValue,
  set: (val) => emit('update:modelValue', val)
});

const formRef = ref(null);

// 提交状态
const submitting = ref(false);

// 摄像机扫描相关状态
const isScanning = ref(false);
const discoveredCameras = ref([]);
const selectedCamera = ref(null);
const scanError = ref('');
const editingCamera = ref(null);
const scanMode = ref('manual_input'); // 扫描模式：auto_scan | all_interfaces | advanced_search | manual_input
const testingStream = ref(false); // RTSP流测试状态
const qrCodeUrl = ref(''); // 二维码URL
const showManualInput = ref(false); // 是否显示手动输入表单
const lastProtocol = ref(''); // 记录上次选择的协议，用于避免重复提示

// ONVIF 自动获取流地址相关状态
const fetchingOnvifStream = ref(false); // ONVIF流地址获取状态
const detectingOnvifServices = ref(false); // ONVIF服务检测状态
const showOnvifDetectionResult = ref(false); // 显示ONVIF检测结果对话框
const onvifDetectionResult = ref(null); // ONVIF检测结果

// 扫描进度相关状态
const scanProgress = ref(0); // 扫描进度 (0-100)
const scanStatus = ref(''); // 扫描状态描述

// 扫描策略选择
const scanStrategy = ref('cache_first'); // 默认缓存优先
const scanStrategies = [
  { value: 'fast', label: '快速模式', description: '仅ONVIF多播发现（2-3秒）' },
  { value: 'balanced', label: '平衡模式', description: 'ONVIF + 子网扫描（5-8秒）' },
  { value: 'thorough', label: '完整模式', description: 'ONVIF + 子网 + 跨网段（10-15秒）' },
  { value: 'cache_first', label: '缓存优先', description: '先检查缓存，过期再扫描' }
];

// 扫描历史记录
const scanHistory = ref([]);

// 跨网段扫描配置
const crossSubnetList = ref('');

// 一键快速扫描 - 优化版：支持多种扫描策略
async function handleQuickScan() {
  if (isScanning.value) {return;}

  isScanning.value = true;
  scanError.value = '';
  discoveredCameras.value = [];
  scanProgress.value = 0;
  scanStatus.value = '正在发现设备...';

  const startTime = Date.now();

  try {
    const { invoke } = await import('@tauri-apps/api/core');

    let result = [];

    // 🎯 根据选择的扫描策略执行扫描
    switch (scanStrategy.value) {
      case 'fast':
        // 快速模式：仅使用 ONVIF 多播发现
        console.log('[摄像机扫描] 快速模式：ONVIF多播发现...');
        scanStatus.value = '正在通过ONVIF协议快速发现设备...';
        scanProgress.value = 10;
        result = await invoke('discover_onvif', { timeoutSecs: 3 });
        scanProgress.value = 100;
        break;

      case 'balanced':
        // 平衡模式：ONVIF + 子网扫描
        console.log('[摄像机扫描] 平衡模式：ONVIF + 子网扫描...');
        scanStatus.value = '正在通过ONVIF协议发现设备...';
        scanProgress.value = 10;

        try {
          const onvifResult = await invoke('discover_onvif', { timeoutSecs: 3 });
          if (onvifResult && onvifResult.length > 0) {
            console.log(`[摄像机扫描] ONVIF发现成功，找到 ${onvifResult.length} 个设备`);
            result = onvifResult;
            scanProgress.value = 50;
          }
        } catch (onvifError) {
          console.warn('[摄像机扫描] ONVIF发现失败:', onvifError);
        }

        if (result.length === 0) {
          scanStatus.value = '正在扫描本地子网...';
          scanProgress.value = 60;
          result = await invoke('scan_all_network_interfaces', { timeoutSecs: 8 });
        }
        scanProgress.value = 100;
        break;

      case 'thorough':
        // 完整模式：ONVIF + 子网扫描 + 跨网段扫描
        console.log('[摄像机扫描] 完整模式：ONVIF + 子网 + 跨网段...');
        scanStatus.value = '正在通过ONVIF协议发现设备...';
        scanProgress.value = 10;

        try {
          const onvifResult = await invoke('discover_onvif', { timeoutSecs: 3 });
          if (onvifResult && onvifResult.length > 0) {
            console.log(`[摄像机扫描] ONVIF发现成功，找到 ${onvifResult.length} 个设备`);
            result = onvifResult;
            scanProgress.value = 30;
          }
        } catch (onvifError) {
          console.warn('[摄像机扫描] ONVIF发现失败:', onvifError);
        }

        if (result.length === 0) {
          scanStatus.value = '正在扫描本地子网...';
          scanProgress.value = 40;
          result = await invoke('scan_all_network_interfaces', { timeoutSecs: 10 });
          scanProgress.value = 70;
        }

        if (result.length === 0 && scanMode.value === 'cross_subnet') {
          const subnets = parseSubnetList(crossSubnetList.value);
          if (subnets.length > 0) {
            scanStatus.value = `正在扫描 ${subnets.length} 个网段...`;
            scanProgress.value = 80;
            result = await invoke('scan_specific_subnets', {
              subnets,
              timeoutSecs: 5
            });
          }
        }
        scanProgress.value = 100;
        break;

      case 'cache_first':
      default:
        // 缓存优先：先检查缓存，过期再扫描
        console.log('[摄像机扫描] 缓存优先模式...');
        scanStatus.value = '正在检查缓存...';
        scanProgress.value = 10;

        try {
          // 先尝试使用缓存
          const cachedResult = await invoke('get_cached_cameras');
          if (cachedResult && cachedResult.length > 0) {
            console.log('[摄像机扫描] 使用缓存数据');
            result = cachedResult;
            scanProgress.value = 100;
            scanStatus.value = '使用缓存数据';
          } else {
            // 缓存为空，执行扫描
            scanStatus.value = '缓存为空，正在扫描...';
            scanProgress.value = 30;

            // 阶段1：ONVIF 多播发现
            try {
              const onvifResult = await invoke('discover_onvif', { timeoutSecs: 3 });
              if (onvifResult && onvifResult.length > 0) {
                console.log(`[摄像机扫描] ONVIF发现成功，找到 ${onvifResult.length} 个设备`);
                result = onvifResult;
                scanProgress.value = 60;
              }
            } catch (onvifError) {
              console.warn('[摄像机扫描] ONVIF发现失败:', onvifError);
            }

            // 阶段2：如果ONVIF没找到设备，使用子网扫描
            if (result.length === 0) {
              scanStatus.value = '正在扫描本地子网...';
              scanProgress.value = 70;
              result = await invoke('scan_all_network_interfaces', { timeoutSecs: 10 });
            }

            // 保存到缓存
            if (result.length > 0) {
              await invoke('save_cameras_cache', { cameras: result });
            }

            scanProgress.value = 100;
          }
        } catch (cacheError) {
          console.warn('[摄像机扫描] 缓存检查失败:', cacheError);
          // 缓存失败，降级到完整扫描
          scanStatus.value = '缓存检查失败，正在扫描...';
          scanProgress.value = 20;

          const onvifResult = await invoke('discover_onvif', { timeoutSecs: 3 });
          if (onvifResult && onvifResult.length > 0) {
            result = onvifResult;
            scanProgress.value = 50;
          }

          if (result.length === 0) {
            scanStatus.value = '正在扫描本地子网...';
            scanProgress.value = 60;
            result = await invoke('scan_all_network_interfaces', { timeoutSecs: 10 });
          }

          scanProgress.value = 100;
        }
        break;
    }

    // 🎯 统一标准化：无论哪种扫描方式，都使用 normalizeDiscoveredCamera
    const rawCameras = Array.isArray(result) ? result : (result?.cameras || []);
    discoveredCameras.value = rawCameras.map(device => normalizeDiscoveredCamera(device, {
      defaultUsername: 'admin',
      defaultPassword: 'admin'
    }));

    const duration = Math.round((Date.now() - startTime) / 1000);

    // 🎯 添加扫描历史记录
    scanHistory.value.unshift({
      timestamp: new Date().toLocaleString(),
      strategy: scanStrategies.find(s => s.value === scanStrategy.value)?.label || '未知',
      duration: duration,
      count: discoveredCameras.value.length,
      success: discoveredCameras.value.length > 0
    });

    // 只保留最近10条记录
    if (scanHistory.value.length > 10) {
      scanHistory.value = scanHistory.value.slice(0, 10);
    }

    scanStatus.value = `扫描完成，耗时 ${duration} 秒`;

    if (discoveredCameras.value.length === 0) {
      ElMessage.warning('未发现摄像机设备，请检查网络连接或手动添加');
    } else {
      ElMessage.success(`发现 ${discoveredCameras.value.length} 台摄像机，耗时 ${duration} 秒`);
    }
  } catch (error) {
    console.error('[摄像机扫描] 失败:', error);
    const rawMessage = String(error ?? '');
    let friendlyMessage = '扫描失败，请检查网络连接或手动输入摄像机地址';

    if (rawMessage.includes('not found')) {
      friendlyMessage = '扫描服务不可用，请重启应用后重试，或手动输入摄像机地址';
    } else if (rawMessage.includes('timeout') || rawMessage.includes('超时')) {
      friendlyMessage = '扫描超时，请检查网络连接或缩小扫描范围';
    } else if (rawMessage.includes('permission') || rawMessage.includes('denied')) {
      friendlyMessage = '网络扫描权限不足，请以管理员身份运行应用';
    }

    scanError.value = friendlyMessage;
    ElMessage.error(friendlyMessage);
  } finally {
    isScanning.value = false;
    // 2秒后重置进度
    setTimeout(() => {
      scanProgress.value = 0;
      scanStatus.value = '';
    }, 2000);
  }
}

// 清空扫描结果
function clearScanResults() {
  discoveredCameras.value = [];
  selectedCamera.value = null;
  editingCamera.value = null;
}

// 🎯 快速连接：直接连接已发现的摄像机（无需重新扫描）
async function quickConnectCamera(camera) {
  if (!camera) {
    ElMessage.warning('请选择一个摄像机');
    return;
  }

  console.log('[摄像机管理] 快速连接摄像机:', camera.address);

  try {
    const { invoke } = await import('@tauri-apps/api/core');

    // 验证摄像机是否在线
    const isOnline = await invoke('test_camera_connection', {
      address: camera.address,
      port: camera.port || 554,
      username: camera.username || 'admin',
      password: camera.password || 'admin'
    });

    if (isOnline) {
      // 直接添加到信号源列表
      const source = {
        name: camera.name || `摄像机_${camera.address}`,
        type: 'networkCamera',
        protocol: camera.protocol || 'rtsp',
        streamUrl: camera.rtsp_url || `rtsp://${camera.address}:554/live/0`,
        cameraIp: camera.address,
        needAuth: !!(camera.username && camera.password),
        username: camera.username || 'admin',
        password: camera.password || 'admin',
        onvifUrl: camera.onvif_url || `http://${camera.address}:2000/onvif/device_service`,
        onvifPort: camera.port || 2000
      };

      // 触发添加信号源事件
      window.dispatchEvent(new CustomEvent('add-source', { detail: source }));
      ElMessage.success(`已添加摄像机: ${camera.address}`);
    } else {
      ElMessage.warning(`摄像机 ${camera.address} 不在线，请检查网络连接`);
    }
  } catch (error) {
    console.error('[摄像机管理] 快速连接失败:', error);
    ElMessage.error('连接失败：' + error);
  }
}

// 🎯 批量快速连接所有已发现的摄像机
async function quickConnectAll() {
  if (discoveredCameras.value.length === 0) {
    ElMessage.warning('请先扫描发现摄像机');
    return;
  }

  console.log('[摄像机管理] 批量快速连接所有摄像机...');

  let successCount = 0;
  let failCount = 0;

  for (const camera of discoveredCameras.value) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');

      const isOnline = await invoke('test_camera_connection', {
        address: camera.address,
        port: camera.port || 554,
        username: camera.username || 'admin',
        password: camera.password || 'admin'
      });

      if (isOnline) {
        const source = {
          name: camera.name || `摄像机_${camera.address}`,
          type: 'networkCamera',
          protocol: camera.protocol || 'rtsp',
          streamUrl: camera.rtsp_url || `rtsp://${camera.address}:554/live/0`,
          cameraIp: camera.address,
          needAuth: !!(camera.username && camera.password),
          username: camera.username || 'admin',
          password: camera.password || 'admin',
          onvifUrl: camera.onvif_url || `http://${camera.address}:2000/onvif/device_service`,
          onvifPort: camera.port || 2000
        };

        window.dispatchEvent(new CustomEvent('add-source', { detail: source }));
        successCount++;
      } else {
        failCount++;
      }
    } catch (error) {
      console.error(`[摄像机管理] 连接 ${camera.address} 失败:`, error);
      failCount++;
    }
  }

  ElMessage.success(`批量连接完成：成功 ${successCount} 个，失败 ${failCount} 个`);
}

// 🎯 清除扫描历史
function clearScanHistory() {
  scanHistory.value = [];
  ElMessage.info('已清除扫描历史');
}

// 解析用户输入的网段列表
function parseSubnetList(input) {
  if (!input || input.trim() === '') {
    return [];
  }

  const subnets = [];
  const lines = input.split(/[\n,]+/).map(line => line.trim()).filter(line => line.length > 0);

  for (const line of lines) {
    // 验证CIDR格式：x.x.x.x/x
    if (line.match(/^\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}\/\d{1,2}$/)) {
      subnets.push(line);
    } else {
      console.warn('[跨网段扫描] 无效的网段格式:', line);
    }
  }

  return subnets;
}

// 加载示例网段
function loadExampleSubnets() {
  crossSubnetList.value = `192.168.2.0/24
192.168.3.0/24
10.0.1.0/24`;
  ElMessage.info('已加载示例网段，请根据实际情况修改');
}

// 清空网段列表
function clearSubnets() {
  crossSubnetList.value = '';
  ElMessage.info('已清空网段列表');
}

// 双击摄像机行进入编辑模式
function handleDoubleClickCamera(row) {
  console.log('[摄像机管理] 双击编辑摄像机:', row.address);
  editingCamera.value = { ...row };
}

// 保存编辑的摄像机信息
function saveCameraEdit() {
  if (editingCamera.value) {
    const index = discoveredCameras.value.findIndex(
      cam => cam.address === editingCamera.value.address
    );
    if (index !== -1) {
      discoveredCameras.value[index] = { ...editingCamera.value };
      console.log('[摄像机管理] 保存摄像机编辑:', editingCamera.value);
    }
    editingCamera.value = null;
  }
}

// 获取协议类型对应的标签类型
function getProtocolType(row) {
  const protocol = row.protocol?.toLowerCase();
  switch (protocol) {
    case 'onvif': return 'success';
    case 'rtsp': return 'primary';
    case 'hikvision': return 'warning';
    case 'dahua': return 'info';
    case 'uniview': return 'danger';
    default: return undefined; // 返回undefined而不是空字符串
  }
}

// 更新摄像机协议类型
function updateCameraProtocol(row) {
  console.log('[摄像机管理] 更新协议类型:', row.address, row.protocol);
  // 可以在这里添加协议变更后的处理逻辑
}

// 编辑对话框状态
const showEditDialog = ref(false);
const editingSource = ref(null); // 当前正在编辑的已添加信号源
const editingCameraData = ref({
  originalAddress: '', // 保存原始地址用于查找
  address: '',
  streamUrl: '',
  protocol: 'rtsp',
  needAuth: false,
  username: '',
  password: '',
  // 🎯 新增：摄像机参数
  resolution: '',      // 分辨率：1280x720, 1920x1080, 2560x1440, 3840x2160
  bitrate: '',         // 码率：128, 256, 512, 1024, 2048, 4096, 8192 (Kbps)
  frameRate: '',       // 帧率：15, 20, 25, 30, 60 (FPS)
  streamType: 'main',  // 码流类型：main, sub, third
  videoCodec: '',      // 视频编码：H.264, H.265, MJPEG
  audioEnable: false   // 是否启用音频
});

// 🎯 监听 edit-network-camera 事件（从 TeacherWindow 触发，ONVIF解析失败后自动打开编辑）
function handleEditNetworkCameraEvent(e) {
  const source = e.detail;
  if (source) {
    console.log('[AddSourceDialog] 收到 edit-network-camera 事件:', source);
    // 切换到网络摄像机类型
    form.value.type = 'networkCamera';
    form.value.protocol = source.protocol || 'rtsp';
    form.value.streamUrl = source.streamUrl || '';
    form.value.cameraIp = source.streamUrl ? getIpFromUrl(source.streamUrl) : '';
    form.value.needAuth = source.needAuth !== false;
    form.value.username = source.username || 'admin';
    form.value.password = source.password || 'admin';
    form.value.onvifUrl = source.onvifUrl || '';
    form.value.onvifPort = source.onvifPort || 2000;
    // 展开手动输入区域
    showManualInput.value = true;
  }
}

onMounted(() => {
  window.addEventListener('edit-network-camera', handleEditNetworkCameraEvent);
});

onUnmounted(() => {
  window.removeEventListener('edit-network-camera', handleEditNetworkCameraEvent);
});

// 协议URL模板配置
const protocolUrlTemplates = {
  rtsp: 'rtsp://{ip}/live/ch1',
  onvif: 'http://{ip}:2000/onvif/device_service',
  hikvision: 'rtsp://{ip}:554/h264/ch1/main/av_stream',
  dahua: 'rtsp://{ip}:554/cam/realmonitor?channel=1&subtype=0',
  tiandy: 'rtsp://{ip}:554/live/ch1',  // 天地伟业
  uniview: 'rtsp://{ip}:554/Streaming/Channels/101'
};

// 计算属性：获取流地址提示
const getStreamUrlPlaceholder = computed(() => {
  const template = protocolUrlTemplates[editingCameraData.value.protocol];
  if (template) {
    const ip = editingCameraData.value.address || '192.168.1.10';
    return template.replace('{ip}', ip);
  }
  return '请输入流地址';
});

const getStreamUrlTip = computed(() => {
  const protocol = editingCameraData.value.protocol;
  const tips = {
    rtsp: 'RTSP格式示例：rtsp://192.168.1.10/live/ch1',
    onvif: 'ONVIF格式示例：http://192.168.1.10:2000/onvif/device_service',
    // 🚫 品牌格式提示已删除，强制使用 ONVIF 协议获取真实 RTSP 地址
  };
  return tips[protocol] || '';
});

// 打开编辑对话框
function openEditDialog(row) {
  console.log('[摄像机管理] 打开编辑对话框:', row);
  const protocol = row.protocol || 'rtsp';
  let streamUrl = row.streamUrl || '';

  // 🎯 优化：根据现有流地址判断应该选择哪种类型
  let selectedStreamUrlType = 'onvif';
  if (streamUrl) {
    if (streamUrl.includes('/onvif/device_service') || streamUrl.startsWith('http://')) {
      selectedStreamUrlType = 'onvif';
    } else {
      selectedStreamUrlType = 'rtsp';
    }
  }

  // 🎯 优化：如果协议是 ONVIF，优先使用 ONVIF 设备服务地址作为流地址
  if (!streamUrl && row.address) {
    if (protocol === 'onvif') {
      // ONVIF 协议：默认使用 ONVIF 设备服务地址
      streamUrl = `http://${row.address}:2000/onvif/device_service`;
      selectedStreamUrlType = 'onvif';
    } else {
      const template = protocolUrlTemplates[protocol];
      if (template) {
        streamUrl = template.replace('{ip}', row.address);
        selectedStreamUrlType = 'rtsp';
      }
    }
  }

  // 🎯 优化：如果 row 中已经有 onvifUrl，优先使用它
  if (row.onvifUrl && protocol === 'onvif') {
    streamUrl = row.onvifUrl;
    selectedStreamUrlType = 'onvif';
  }

  // 设置流地址类型
  streamUrlType.value = selectedStreamUrlType;

  editingCameraData.value = {
    originalAddress: row.address || '',
    address: row.address || '',
    streamUrl: streamUrl,
    protocol: protocol,
    needAuth: row.needAuth || (protocol === 'onvif'),
    username: row.username || '',
    password: row.password || '',
    // 🎯 初始化摄像机参数（从 row 中获取，如果存在）
    resolution: row.resolution || '',
    bitrate: row.bitrate || '',
    frameRate: row.frameRate || '',
    streamType: row.streamType || 'main',
    videoCodec: row.videoCodec || '',
    audioEnable: row.audioEnable || false,
    // 🎯 新增：ONVIF 设备信息
    deviceInfo: row.deviceInfo || null,
    onvifUrl: row.onvifUrl || ''
  };
  showEditDialog.value = true;
}

// 关闭编辑对话框
function closeEditDialog() {
  showEditDialog.value = false;
  editingCameraData.value = {
    originalAddress: '',
    address: '',
    streamUrl: '',
    protocol: 'rtsp',
    needAuth: false,
    username: '',
    password: '',
    // 🎯 重置摄像机参数
    resolution: '',
    bitrate: '',
    frameRate: '',
    streamType: 'main',
    videoCodec: '',
    audioEnable: false,
    // 🎯 重置 ONVIF 设备信息
    deviceInfo: null,
    onvifUrl: ''
  };
  fetchingDeviceInfo.value = false;
  applyingDeviceInfo.value = false;
}

// 🎯 获取 ONVIF 设备信息状态
const fetchingDeviceInfo = ref(false);
const applyingDeviceInfo = ref(false);

// 🎯 流地址类型：onvif 或 rtsp
const streamUrlType = ref('onvif');

// 🎯 获取 ONVIF 设备信息
async function fetchOnvifDeviceInfo() {
  if (editingCameraData.value.protocol !== 'onvif') {
    ElMessage.warning('请先选择 ONVIF 协议');
    return;
  }

  if (!editingCameraData.value.address) {
    ElMessage.error('请输入摄像机 IP 地址');
    return;
  }

  fetchingDeviceInfo.value = true;

  try {
    const { invoke } = await import('@tauri-apps/api/core');

    // 调用后端 ONVIF 设备信息获取
    const deviceInfo = await invoke('get_onvif_device_info', {
      ip: editingCameraData.value.address,
      port: Number(editingCameraData.value.onvifUrl ? new URL(editingCameraData.value.onvifUrl).port : 2000),
      username: editingCameraData.value.username,
      password: editingCameraData.value.password
    });

    if (deviceInfo) {
      editingCameraData.value.deviceInfo = deviceInfo;
      editingCameraData.value.onvifUrl = editingCameraData.value.onvifUrl || 
        `http://${editingCameraData.value.address}:2000/onvif/device_service`;

      // 🎯 自动填充从设备获取的参数
      if (deviceInfo.resolution) {
        editingCameraData.value.resolution = deviceInfo.resolution;
      }
      if (deviceInfo.frameRate) {
        editingCameraData.value.frameRate = deviceInfo.frameRate.toString();
      }
      if (deviceInfo.videoCodec) {
        editingCameraData.value.videoCodec = deviceInfo.videoCodec;
      }

      ElMessage.success('设备信息获取成功');
      console.log('[摄像机管理] ONVIF 设备信息:', deviceInfo);
    } else {
      ElMessage.warning('无法获取设备信息，请检查网络连接和认证信息');
    }
  } catch (error) {
    console.error('[摄像机管理] 获取 ONVIF 设备信息失败:', error);
    ElMessage.error('获取设备信息失败: ' + error);
  } finally {
    fetchingDeviceInfo.value = false;
  }
}

// 🎯 应用参数到 ONVIF 设备
async function applyOnvifDeviceInfo() {
  if (editingCameraData.value.protocol !== 'onvif') {
    ElMessage.warning('请先选择 ONVIF 协议');
    return;
  }

  if (!editingCameraData.value.deviceInfo) {
    ElMessage.warning('请先获取设备信息');
    return;
  }

  applyingDeviceInfo.value = true;

  try {
    const { invoke } = await import('@tauri-apps/api/core');

    // 调用后端 ONVIF 参数设置
    const result = await invoke('set_onvif_device_params', {
      address: editingCameraData.value.address,
      port: Number(editingCameraData.value.onvifUrl ? new URL(editingCameraData.value.onvifUrl).port : 2000),
      username: editingCameraData.value.username,
      password: editingCameraData.value.password,
      params: {
        resolution: editingCameraData.value.resolution,
        bitrate: editingCameraData.value.bitrate,
        frameRate: editingCameraData.value.frameRate,
        streamType: editingCameraData.value.streamType,
        videoCodec: editingCameraData.value.videoCodec,
        audioEnable: editingCameraData.value.audioEnable
      }
    });

    if (result.success) {
      ElMessage.success('参数已应用到摄像机');
      console.log('[摄像机管理] 参数已应用到摄像机:', result);
    } else {
      ElMessage.warning('参数应用失败: ' + result.message);
    }
  } catch (error) {
    console.error('[摄像机管理] 应用参数到 ONVIF 设备失败:', error);
    ElMessage.error('参数应用失败: ' + error);
  } finally {
    applyingDeviceInfo.value = false;
  }
}

// 处理IP地址变化，自动更新流地址模板
function handleIpChange() {
  if (editingCameraData.value.address && !editingCameraData.value.streamUrl) {
    if (editingCameraData.value.protocol === 'onvif' && streamUrlType.value === 'onvif') {
      // ONVIF 协议，使用 ONVIF 设备服务地址
      editingCameraData.value.streamUrl = `http://${editingCameraData.value.address}:2000/onvif/device_service`;
    } else {
      const template = protocolUrlTemplates[editingCameraData.value.protocol];
      if (template) {
        editingCameraData.value.streamUrl = template.replace('{ip}', editingCameraData.value.address);
      }
    }
  }
}

// 🎯 监听流地址类型变化，自动更新流地址
watch(streamUrlType, (newType, oldType) => {
  if (editingCameraData.value.protocol === 'onvif' && editingCameraData.value.address) {
    if (newType === 'onvif') {
      // 切换到 ONVIF 设备服务地址
      editingCameraData.value.streamUrl = `http://${editingCameraData.value.address}:2000/onvif/device_service`;
    } else {
      // 切换到 RTSP 流地址
      const template = protocolUrlTemplates['rtsp'];
      if (template) {
        editingCameraData.value.streamUrl = template.replace('{ip}', editingCameraData.value.address);
      }
    }
  }
});

// 处理协议变化，更新流地址模板
watch(() => editingCameraData.value.protocol, (newProtocol, oldProtocol) => {
  // 只有当流地址是旧的协议模板时才更新
  if (oldProtocol && editingCameraData.value.address) {
    const oldTemplate = protocolUrlTemplates[oldProtocol];
    const currentUrl = editingCameraData.value.streamUrl;

    // 检查当前URL是否匹配旧协议模板
    if (oldTemplate && currentUrl && currentUrl.includes(editingCameraData.value.address)) {
      const newTemplate = protocolUrlTemplates[newProtocol];
      if (newTemplate) {
        editingCameraData.value.streamUrl = newTemplate.replace('{ip}', editingCameraData.value.address);
      }
    }
  }

  // ONVIF协议默认需要认证
  if (newProtocol === 'onvif') {
    editingCameraData.value.needAuth = true;
  } else if (newProtocol === 'rtsp') {
    editingCameraData.value.needAuth = false;
  }
});

// 保存编辑的摄像机信息
function saveCameraChanges() {
  if (!editingCameraData.value.address) {
    ElMessage.error('请输入IP地址');
    return;
  }

  // 清理 URL 中的反引号和多余空格
  editingCameraData.value.streamUrl = cleanUrl(editingCameraData.value.streamUrl);

  // 如果是编辑已添加的信号源
  if (editingSource.value) {
    const updatedSource = {
      ...editingSource.value,
      protocol: editingCameraData.value.protocol,
      streamUrl: editingCameraData.value.streamUrl,
      onvifUrl: editingCameraData.value.protocol === 'onvif'
        ? editingCameraData.value.streamUrl
        : editingSource.value.onvifUrl,
      needAuth: editingCameraData.value.needAuth,
      username: editingCameraData.value.username,
      password: editingCameraData.value.password,
      // 🎯 保存摄像机参数
      resolution: editingCameraData.value.resolution,
      bitrate: editingCameraData.value.bitrate,
      frameRate: editingCameraData.value.frameRate,
      streamType: editingCameraData.value.streamType,
      videoCodec: editingCameraData.value.videoCodec,
      audioEnable: editingCameraData.value.audioEnable,
      // 🎯 保存 ONVIF 设备信息
      deviceInfo: editingCameraData.value.deviceInfo,
      onvifUrl: editingCameraData.value.onvifUrl
    };

    emit('update-network-camera', updatedSource);
    console.log('[摄像机管理] 更新已添加的摄像机:', updatedSource);
    ElMessage.success('摄像机信息已更新');
    closeEditDialog();
    editingSource.value = null;
    return;
  }

  // 否则是编辑扫描结果列表中的摄像机
  const index = discoveredCameras.value.findIndex(
    cam => cam.address === editingCameraData.value.originalAddress
  );

  if (index !== -1) {
    // 使用新地址更新摄像机
    const updatedCamera = {
      ...discoveredCameras.value[index],
      ...editingCameraData.value,
      // 🎯 保存摄像机参数
      resolution: editingCameraData.value.resolution,
      bitrate: editingCameraData.value.bitrate,
      frameRate: editingCameraData.value.frameRate,
      streamType: editingCameraData.value.streamType,
      videoCodec: editingCameraData.value.videoCodec,
      audioEnable: editingCameraData.value.audioEnable,
      // 🎯 保存 ONVIF 设备信息
      deviceInfo: editingCameraData.value.deviceInfo,
      onvifUrl: editingCameraData.value.onvifUrl
    };
    // 如果地址改变了，需要从新地址的角度更新（但这里我们是更新整个列表，所以保持原样）
    discoveredCameras.value[index] = updatedCamera;
    console.log('[摄像机管理] 更新摄像机信息:', updatedCamera);
  } else {
    // 如果找不到，尝试用新地址查找
    const newIndex = discoveredCameras.value.findIndex(
      cam => cam.address === editingCameraData.value.address
    );

    if (newIndex !== -1) {
      // 地址已存在，更新其他信息
      discoveredCameras.value[newIndex] = {
        ...discoveredCameras.value[newIndex],
        ...editingCameraData.value,
        originalAddress: editingCameraData.value.address,
        // 🎯 保存摄像机参数
        resolution: editingCameraData.value.resolution,
        bitrate: editingCameraData.value.bitrate,
        frameRate: editingCameraData.value.frameRate,
        streamType: editingCameraData.value.streamType,
        videoCodec: editingCameraData.value.videoCodec,
        audioEnable: editingCameraData.value.audioEnable,
        // 🎯 保存 ONVIF 设备信息
        deviceInfo: editingCameraData.value.deviceInfo,
        onvifUrl: editingCameraData.value.onvifUrl
      };
      console.log('[摄像机管理] 地址已存在，更新信息:', discoveredCameras.value[newIndex]);
    } else {
      // 添加新摄像机
      const newCamera = {
        ...editingCameraData.value,
        originalAddress: editingCameraData.value.address,
        // 🎯 保存摄像机参数
        resolution: editingCameraData.value.resolution,
        bitrate: editingCameraData.value.bitrate,
        frameRate: editingCameraData.value.frameRate,
        streamType: editingCameraData.value.streamType,
        videoCodec: editingCameraData.value.videoCodec,
        audioEnable: editingCameraData.value.audioEnable,
        // 🎯 保存 ONVIF 设备信息
        deviceInfo: editingCameraData.value.deviceInfo,
        onvifUrl: editingCameraData.value.onvifUrl
      };
      discoveredCameras.value.push(newCamera);
      console.log('[摄像机管理] 添加新摄像机:', newCamera);
    }
  }

  ElMessage.success('摄像机信息已保存');
  closeEditDialog();
}

const form = ref({
  type: 'localDevice',
  // 通用字段
  name: '',
  deviceId: '',
  // 本地设备类别
  deviceCategory: 'camera',

  // 采集卡相关
  inputInterface: 'hdmi',
  cardResolution: 'auto',

  // 高拍仪相关
  scanMode: 'single',
  autoEnhance: false,
  autoCrop: false,

  // 网络摄像头/串流相关
  protocol: 'rtsp',
  streamUrl: '',
  cameraIp: '', // 摄像机IP地址（ONVIF专用）
  onvifUrl: '', // ONVIF设备服务地址
  onvifPort: 2000, // ONVIF端口，默认2000（不同品牌可能不同）
  needAuth: true, // 🎯 默认开启认证，防止 FFmpeg 连接失败
  username: 'admin',
  password: 'admin',
  authToken: '',
  bufferTime: 1000,

  // 本地视频相关
  filePath: '',
  file: null,
  loop: false,
  autoPlay: true,
  muted: false,

  // 文档课件相关
  displayMode: 'slideshow',
  zoom: 100
});

const rules = {
  name: [{ max: 100, message: '名称不能超过100个字符', trigger: 'blur' }],
  deviceId: [{ required: true, message: '请选择设备', trigger: 'change' }],
  streamUrl: [
    {
      required: false,
      validator: (rule, value, callback) => {
        // 当协议是ONVIF时，streamUrl是可选的
        if (form.value.protocol === 'onvif') {
          callback();
          return;
        }

        // 🎯 只有当类型是网络摄像机时才强制验证streamUrl
        // 避免在切换类型时因protocol默认为rtsp而误触发验证
        if (form.value.type === 'networkCamera') {
          if (!value) {
            callback(new Error('请输入流媒体地址'));
          } else if (!/^(rtsp|rtmp|hls|http|ws|srt):\/\//.test(value)) {
            callback(new Error('请输入有效的URL地址'));
          } else {
            callback();
          }
        } else {
          callback();
        }
      },
      trigger: 'blur'
    }
  ],
  onvifUrl: [
    {
      required: false,
      validator: (rule, value, callback) => {
        // 只有当协议是ONVIF时才验证
        if (form.value.protocol === 'onvif') {
          if (!value) {
            callback(new Error('请输入ONVIF设备服务地址'));
          } else if (!/^https?:\/\//.test(value)) {
            callback(new Error('请输入有效的ONVIF URL地址'));
          } else {
            callback();
          }
        } else {
          callback();
        }
      },
      trigger: 'blur'
    }
  ]
};

// ==================== Computed ====================

// 信号源类型分组（使用常量定义）
const sourceTypeGroups = computed(() => {
  return SOURCE_TYPE_GROUPS.map(group => ({
    name: group.name,
    icon: group.icon,
    iconComponent: group.iconComponent || null,
    types: group.types
      .map(typeValue => SOURCE_TYPE_OPTIONS.find(t => t.value === typeValue))
      .filter(Boolean)
  })).filter(group => group.types.length > 0);
});

// 当前选中类别的设备列表
const currentDevices = computed(() => {
  switch (form.value.deviceCategory) {
    case 'camera':
      return props.localDevices;
    case 'captureCard':
      return props.captureDevices;
    case 'scanner':
      return props.scannerDevices;
    default:
      return [];
  }
});

// 获取设备类别标签
function getDeviceCategoryLabel(category) {
  const labels = {
    camera: 'USB摄像头',
    captureCard: '采集卡',
    scanner: '高拍仪'
  };
  return labels[category] || '设备';
}

// ==================== Methods ====================

// 事件处理函数
function handleClose() {
  resetForm();
}

function handleRefreshSources() {
  emit('refresh-sources');
}

function handleAddToPreview(source) {
  emit('add-to-preview', source);
}

function handleRemoveFromPreview(sourceId) {
  emit('remove-from-preview', sourceId);
}

function handleRenameSource(source) {
  emit('rename-source', source);
}

function handleEditNetworkCamera(source) {
  console.log('[摄像机管理] 编辑已添加的摄像机:', source);

  const protocol = source.protocol || 'rtsp';
  let streamUrl = '';

  // 根据协议获取流地址，并清理反引号和空格
  if (protocol === 'onvif') {
    streamUrl = cleanUrl(source.onvifUrl || '');
  } else {
    streamUrl = cleanUrl(source.streamUrl || '');
  }

  // 打开编辑对话框
  editingCameraData.value = {
    originalAddress: source.id, // 使用source.id作为原始标识
    address: source.streamUrl ? getIpFromUrl(streamUrl) : '',
    streamUrl: streamUrl,
    protocol: protocol,
    needAuth: source.needAuth || (protocol === 'onvif'),
    username: source.username || '',
    password: source.password || ''
  };
  showEditDialog.value = true;

  // 保存当前source以便后续更新
  editingSource.value = source;
}

function handleDeleteSource(sourceId) {
  emit('delete-source', sourceId);
}

// 从URL中提取IP地址
function getIpFromUrl(url) {
  try {
    const urlObj = new URL(url);
    return urlObj.hostname;
  } catch {
    // 如果URL格式不正确，尝试用正则提取IP
    const ipMatch = url.match(/(\d+\.\d+\.\d+\.\d+)/);
    return ipMatch ? ipMatch[1] : '';
  }
}

async function handleSubmit() {
  if (submitting.value) {return;} // 防止重复提交

  try {
    submitting.value = true;

    await formRef.value?.validate();

    // 清理 URL 中的反引号和多余空格
    if (form.value.streamUrl) {
      form.value.streamUrl = cleanUrl(form.value.streamUrl);
    }
    if (form.value.onvifUrl) {
      form.value.onvifUrl = cleanUrl(form.value.onvifUrl);
    }

    // 🎯 名称留空时按设备/地址自动生成，并保证不与已添加信号源重名
    if (!form.value.name || !form.value.name.trim()) {
      form.value.name = getDefaultSourceName();
    }
    form.value.name = makeUniqueSourceName(form.value.name);

    // 🎯 RTSP 地址预验证（可选，不阻塞提交）
    if (form.value.type === 'rtsp' && form.value.streamUrl) {
      try {
        const { invoke } = await import('@tauri-apps/api/core');
        const valid = await invoke('validate_rtsp_address', { rtspUrl: form.value.streamUrl });
        if (valid) {
          console.log('[AddSourceDialog] ✅ RTSP 地址验证通过');
        } else {
          console.warn('[AddSourceDialog] ⚠️ RTSP 地址验证未通过，仍允许提交');
        }
      } catch (e) {
        console.debug('[AddSourceDialog] RTSP 验证服务暂不可用，跳过预验证');
      }
    }

    console.log('[AddSourceDialog] ✅ 提交信号源配置');

    emit('submit-source-form', { ...form.value });

    // 提交成功后关闭对话框（由父组件控制）
    // visible.value = false; // 如果需要自动关闭，取消注释这行
  } catch (error) {
    console.error('表单验证失败:', error);
  } finally {
    submitting.value = false;
  }
}

// ==================== 摄像机扫描相关方法 ====================

/**
 * 扫描局域网摄像机设备（优化版）
 */
async function handleScanCameras() {
  if (isScanning.value) {return;}

  isScanning.value = true;
  scanError.value = '';
  discoveredCameras.value = [];

  try {
    const { invoke } = await import('@tauri-apps/api/core');

    // 先获取本地IP用于诊断
    let localIp = '';
    let allInterfaces = [];
    try {
      localIp = await invoke('get_local_ip');
      console.log('[摄像机扫描] 主网卡IP:', localIp);

      // 🎯 获取所有网络接口信息
      try {
        const interfacesInfo = await invoke('get_network_interfaces_info');
        if (interfacesInfo && interfacesInfo.interfaces) {
          allInterfaces = interfacesInfo.interfaces;
          console.log('[摄像机扫描] 检测到网络接口:', allInterfaces);
        }
      } catch (e) {
        console.warn('[摄像机扫描] 无法获取网络接口信息:', e);
      }
    } catch (e) {
      console.warn('[摄像机扫描] 无法获取本地IP:', e);
    }

    // 尝试多种扫描方式
    let found = [];
    const scanMethods = [
      { name: 'ONVIF发现', method: 'onvif_discover_devices', timeout: 5 },
      { name: '子网扫描', method: 'scan_local_subnet', timeout: 5 },
      { name: '综合发现', method: 'discover_all_cameras', timeout: 5 },
      { name: '多网卡扫描', method: 'scan_all_network_interfaces', timeout: 5 } // 🎯 新增：扫描所有网卡
    ];

    for (const method of scanMethods) {
      console.log(`[摄像机扫描] 尝试 ${method.name}...`);

      // 🎯 特殊处理多网卡扫描
      if (method.method === 'scan_all_network_interfaces') {
        ElMessage.info({
          message: `正在扫描所有网络接口（${allInterfaces.length}个）...`,
          duration: 3000
        });
      }

      try {
        const result = await invoke(method.method, { timeoutSecs: method.timeout });

        // 处理不同返回格式
        if (Array.isArray(result)) {
          found = result;
        } else if (result.cameras && Array.isArray(result.cameras)) {
          found = result.cameras;
        }

        if (found.length > 0) {
          console.log(`[摄像机扫描] ${method.name} 成功，发现 ${found.length} 个设备`);
          break;
        }
      } catch (error) {
        console.warn(`[摄像机扫描] ${method.name} 失败:`, error.message);
      }
    }

    // 处理发现的设备 - 使用统一数据格式标准化
    if (found.length > 0) {
      discoveredCameras.value = found.map(device => normalizeDiscoveredCamera(device, {
        defaultUsername: 'admin',
        defaultPassword: 'admin'
      }));

      ElMessage.success(`成功发现 ${discoveredCameras.value.length} 个摄像机设备`);
    } else {
      // 构建详细的错误提示
      const suggestions = [];

      if (!localIp) {
        suggestions.push('• 无法检测到本地IP，请检查网络连接');
      } else {
        const ipParts = localIp.split('.');
        if (ipParts.length === 4) {
          suggestions.push(`• 当前主网卡: ${ipParts[0]}.${ipParts[1]}.${ipParts[2]}.x`);
        }
      }

      // 🎯 显示所有检测到的网络接口
      if (allInterfaces.length > 1) {
        suggestions.push(`• 检测到 ${allInterfaces.length} 个网络接口:`);
        allInterfaces.forEach(iface => {
          suggestions.push(`   - ${iface.name}: ${iface.ip}`);
        });
        suggestions.push('• 已自动扫描所有网卡，如仍未发现请手动输入');
      } else {
        suggestions.push('• 确认摄像机已通电并连接到同一网络');
        suggestions.push('• 检查摄像机是否启用了ONVIF或RTSP服务');
        suggestions.push('• 尝试手动输入摄像机IP地址');
        suggestions.push('• 检查Windows防火墙是否阻止了UDP多播');
      }

      scanError.value = '未发现摄像机设备\n\n建议检查：\n' + suggestions.join('\n');

      ElMessage.warning({
        message: '未发现设备，建议尝试手动添加',
        duration: 5000
      });
    }
  } catch (error) {
    scanError.value = '扫描失败: ' + error.message;
    console.error('[摄像机扫描] 扫描失败:', error);

    ElMessage.error({
      message: '扫描过程发生错误，请查看控制台日志',
      duration: 5000
    });
  } finally {
    isScanning.value = false;
  }
}

/**
 * 选择发现的摄像机
 */
function selectDiscoveredCamera(camera) {
  selectedCamera.value = camera;



  // 🎯 阶段2重构：使用标准化数据填充表单
  // camera 已经是 normalizeDiscoveredCamera 处理过的标准格式

  // 设置协议（优先使用 capabilities 判断）
  const isOnvif = camera.capabilities?.supportsOnvif || camera.protocol === 'onvif';
  form.value.protocol = isOnvif ? 'onvif' : (camera.protocol || 'rtsp');

  // 设置名称
  form.value.name = camera.name || `摄像机_${camera.address?.split('.').pop() || '未知'}`;

  // 处理URL：标准化数据中已有 rtspUrl 和 onvifUrl
  if (form.value.protocol === 'onvif') {
    form.value.onvifUrl = cleanUrl(camera.onvifUrl || `http://${camera.address}:2000/onvif/device_service`);
    form.value.streamUrl = '';
  } else {
    // 优先使用标准化的 rtspUrl，否则智能推荐
    form.value.streamUrl = cleanUrl(camera.rtspUrl || camera.streamUrl || getSuggestedRtspUrl(camera));
  }

  // 处理认证信息
  if (camera.needAuth || camera.username || form.value.protocol === 'onvif') {
    form.value.needAuth = true;
    form.value.username = camera.username || 'admin';
    form.value.password = camera.password || 'admin';
  } else {
    form.value.needAuth = false;
  }

  // 根据协议类型给出相应提示（只在协议改变时显示）
  if (lastProtocol.value !== form.value.protocol) {
    if (form.value.protocol === 'onvif') {
      ElMessage.success({
        message: '已自动选择ONVIF协议，请确认ONVIF服务地址并填写认证信息',
        duration: 5000
      });
    } else {
      ElMessage.warning({
        message: '已自动填写 RTSP 地址模板，请根据实际摄像机型号修改路径后缀',
        duration: 5000
      });
    }
    lastProtocol.value = form.value.protocol;
  }
}

/**
 * 编辑发现的摄像机信息
 */
function editDiscoveredCamera(camera) {
  editingCamera.value = { ...camera };

  // 先选择摄像机以填充表单
  selectDiscoveredCamera(camera);

  // 滚动到表单区域
  setTimeout(() => {
    const formContainer = document.querySelector('.source-form-container');
    if (formContainer) {
      formContainer.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }
  }, 100);

  ElMessage({
    type: 'info',
    message: '已将摄像机信息填入表单，请修改后点击底部"确定"按钮添加',
    duration: 3000
  });
}

/**
 * 确认添加摄像机
 */
function confirmAddCamera(camera) {
  // 如果没有选择，先选择
  if (selectedCamera.value?.address !== camera.address) {
    selectDiscoveredCamera(camera);
  }

  // 直接提交
  handleSubmit();
}

/**
 * 从高级搜索面板选择摄像机
 * 🎯 阶段2重构：使用统一数据格式
 */
function handleCameraFromDiscovery(cameraData) {
  console.log('[AddSourceDialog] 从高级搜索面板选择摄像机:', cameraData);

  // 标准化数据（如果来自高级搜索面板可能未经过 normalizeDiscoveredCamera）
  const normalized = cameraData.type === 'networkCamera' ? cameraData : normalizeDiscoveredCamera(cameraData);

  // 切换到手动输入模式，显示表单
  scanMode.value = 'manual_input';

  // 填充表单数据
  form.value.protocol = normalized.capabilities?.supportsOnvif ? 'onvif' : (normalized.protocol || 'rtsp');
  form.value.streamUrl = normalized.rtspUrl || normalized.streamUrl || `rtsp://${normalized.address}:554/stream`;
  form.value.name = normalized.name || `摄像机_${normalized.address?.split('.').pop() || '未知'}`;

  // 认证信息
  if (normalized.username) {
    form.value.needAuth = true;
    form.value.username = normalized.username;
    form.value.password = normalized.password || '';
  } else {
    form.value.needAuth = false;
  }

  ElMessage.success({
    message: '已从高级搜索面板加载摄像机信息，请确认后点击底部"确定"按钮添加',
    duration: 3000
  });

  // 滚动到表单区域
  setTimeout(() => {
    const formContainer = document.querySelector('.source-form-container');
    if (formContainer) {
      formContainer.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }
  }, 100);
}

/**
 * 选择RTSP URL模板
 */
// 🚫 selectRtspTemplate 函数已禁用，不再使用品牌模板
// 强制使用 ONVIF 协议获取真实的 RTSP 地址
function selectRtspTemplate(brand) {
  console.warn('[AddSourceDialog] 🚫 品牌模板已禁用，请使用 ONVIF 协议获取真实 RTSP 地址')
  ElMessage.warning('品牌模板已禁用，请使用 ONVIF 协议自动获取 RTSP 地址')
}

/**
 * 获取品牌名称
 */
function getBrandName(brand) {
  const brands = {
    // 🚫 品牌标签已删除
  };
  return brands[brand] || brand;
}

/**
 * 复制ONVIF示例格式到剪贴板
 */
async function copyOnvifExample() {
  const exampleUrl = 'http://192.168.1.118:2000/onvif/device_service';
  try {
    await navigator.clipboard.writeText(exampleUrl);
    ElMessage.success('ONVIF示例格式已复制到剪贴板');
  } catch (error) {
    console.error('复制失败:', error);
    ElMessage.error('复制失败，请手动输入');
  }
}

/**
 * 设置ONVIF示例格式
 */
function setOnvifExample(type) {
  // 尝试从现有 URL 中提取 IP，如果没有则使用默认值
  const ipMatch = form.value.onvifUrl?.match(/https?:\/\/([^:/]+)/)?.[1] || '192.168.1.100';

  // 🚫 品牌示例已删除，只保留默认格式
  form.value.onvifUrl = `http://${ipMatch}:80/onvif/device_service`;
}

/**
 * 获取ONVIF品牌名称
 */
function getOnvifBrandName(type) {
  const brands = {
    'default': '默认',
    // 🚫 品牌标签已删除
  };
  return brands[type] || type;
}

/**
 * 测试RTSP流连接
 */
async function testRtspStream() {
  if (!form.value.streamUrl) {
    ElMessage.warning('请先输入流媒体地址');
    return;
  }

  testingStream.value = true;

  try {
    // 验证URL格式
    const urlPattern = /^(rtsp|rtmp|hls|http|ws|srt):\/\/[^\s]+$/;
    if (!urlPattern.test(form.value.streamUrl)) {
      ElMessage.error('URL格式不正确，请检查');
      testingStream.value = false;
      return;
    }

    // 提示用户进行实际测试
    ElMessage.info({
      message: '请在VLC播放器中测试此URL：\n' + form.value.streamUrl + '\n\n如能正常播放，则配置正确',
      duration: 8000,
      showClose: true
    });

    // 复制到剪贴板方便用户测试
    try {
      await navigator.clipboard.writeText(form.value.streamUrl);
      ElMessage.success('RTSP地址已复制到剪贴板');
    } catch (e) {
      console.warn('复制失败:', e);
    }
  } catch (error) {
    ElMessage.error('测试失败: ' + error.message);
  } finally {
    testingStream.value = false;
  }
}

function resetForm() {
  form.value = {
    type: 'localDevice',
    // 通用字段
    name: '',
    deviceId: '',
    // 本地设备类别
    deviceCategory: 'camera',

    // 采集卡相关
    inputInterface: 'hdmi',
    cardResolution: 'auto',

    // 高拍仪相关
    scanMode: 'single',
    autoEnhance: false,
    autoCrop: false,

    // 网络摄像头/串流相关
    protocol: 'rtsp',
    streamUrl: '',
    cameraIp: '', // 摄像机IP地址（ONVIF专用）
    onvifUrl: '', // ONVIF设备服务地址
    onvifPort: 2000, // ONVIF端口，默认2000（不同品牌可能不同）
    needAuth: false, // 默认不需要认证，用户可根据实际情况勾选
    username: '',
    password: '',
    authToken: '',
    bufferTime: 1000,

    // 本地视频相关
    filePath: '',
    file: null,
    loop: false,
    autoPlay: true,
    muted: false,

    // 文档课件相关
    displayMode: 'slideshow',
    zoom: 100
  };
  formRef.value?.clearValidate();

  // 重置扫描模式
  scanMode.value = 'manual_input';
}

/**
 * 获取USB摄像头设备显示标签
 */
function getCameraDeviceLabel(device) {
  if (!device) {return '';}
  return device.label || device.deviceId || '未知设备';
}

/**
 * 获取采集卡设备显示标签
 */
function getCaptureDeviceLabel(device) {
  if (!device) {return '';}
  const interfaceInfo = device.interface_type ? ` (${device.interface_type})` : '';
  const resolutionInfo = device.resolution ? ` - ${device.resolution}` : '';
  return `${device.name}${interfaceInfo}${resolutionInfo}`;
}

/**
 * 获取高拍仪设备显示标签
 */
function getScannerDeviceLabel(device) {
  if (!device) {return '';}
  const interfaceInfo = device.interface_type ? ` (${device.interface_type})` : '';
  const resolutionInfo = device.resolution ? ` - ${device.resolution}` : '';
  return `${device.name}${interfaceInfo}${resolutionInfo}`;
}

/**
 * 按当前表单内容生成默认信号源名称
 * 同一台网络摄像机重复添加时，名称会带上 IP 尾号以便区分
 */
function getDefaultSourceName() {
  if (form.value.type === 'networkCamera') {
    const url = form.value.onvifUrl || form.value.streamUrl || '';
    const ipMatch = url.match(/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})/);
    const ipTail = ipMatch ? ipMatch[1].split('.').pop() : '';
    return ipTail ? `网络摄像机_${ipTail}` : '网络摄像机';
  }

  if (form.value.type === 'localDevice') {
    const categoryLabels = {
      camera: 'USB摄像头',
      captureCard: '采集卡',
      scanner: '高拍仪'
    };
    const label = categoryLabels[form.value.deviceCategory] || '本地设备';
    const device = form.value.deviceCategory === 'camera'
      ? props.localDevices.find(d => d.deviceId === form.value.deviceId)
      : (form.value.deviceCategory === 'captureCard'
        ? props.captureDevices.find(d => d.id === form.value.deviceId)
        : props.scannerDevices.find(d => d.id === form.value.deviceId));
    const deviceName = device?.label || device?.name;
    return deviceName ? `${label}_${deviceName}` : label;
  }

  return '新信号源';
}

/**
 * 判断信号源名称是否已被占用（同名同类型）
 */
function isSourceNameTaken(name, excludeId = null) {
  const target = (name || '').trim();
  if (!target) {return false;}
  return props.sources.some(s => {
    if (s.id === excludeId) {return false;}
    return s.type === form.value.type && (s.name || '').trim() === target;
  });
}

/**
 * 生成不重复的信号源名称：在重名时追加递增编号
 * 如 "USB Camera" 已存在 → "USB Camera (2)"
 */
function makeUniqueSourceName(baseName, excludeId = null) {
  const base = (baseName || '').trim();
  if (!base) {return base;}
  if (!isSourceNameTaken(base, excludeId)) {return base;}
  for (let i = 2; i < 1000; i++) {
    const candidate = `${base} (${i})`;
    if (!isSourceNameTaken(candidate, excludeId)) {return candidate;}
  }
  return `${base} (${Date.now() % 10000})`;
}

/**
 * 采集卡设备选择变化处理
 */
function handleCaptureDeviceChange(deviceId) {
  const device = props.captureDevices.find(d => d.id === deviceId);
  if (device) {
    // 自动填充信号源名称（避免与已添加信号源重名）
    if (!form.value.name) {
      form.value.name = makeUniqueSourceName(device.name);
    }
    // 自动设置分辨率(如果设备提供)
    if (device.resolution && form.value.resolution === 'auto') {
      form.value.resolution = device.resolution;
    }
    console.log('[采集卡] 选择设备:', device);
  }
}

/**
 * 高拍仪设备选择变化处理
 */
function handleScannerDeviceChange(deviceId) {
  const device = props.scannerDevices.find(d => d.id === deviceId);
  if (device) {
    // 自动填充信号源名称（避免与已添加信号源重名）
    if (!form.value.name) {
      form.value.name = makeUniqueSourceName(device.name);
    }
    console.log('[高拍仪] 选择设备:', device);
  }
}

/**
 * 本地摄像头设备选择变化处理
 */
function handleCameraDeviceChange(deviceId) {
  const device = props.localDevices.find(d => d.deviceId === deviceId);
  if (device) {
    // 自动填充信号源名称（避免与已添加信号源重名）
    if (!form.value.name) {
      form.value.name = makeUniqueSourceName(device.label || `摄像头_${deviceId.slice(0, 8)}`);
    }
    console.log('[本地摄像头] 选择设备:', device);
  }
}

/**
 * 设备类别变化处理
 */
function handleDeviceCategoryChange() {
  // 切换设备类别时清空已选设备
  form.value.deviceId = '';
  form.value.name = '';
}

/**
 * 本地设备选择变化处理（统一处理摄像头、采集卡、高拍仪）
 */
function handleLocalDeviceChange(deviceId) {
  const category = form.value.deviceCategory;

  if (category === 'camera') {
    handleCameraDeviceChange(deviceId);
  } else if (category === 'captureCard') {
    handleCaptureDeviceChange(deviceId);
  } else if (category === 'scanner') {
    handleScannerDeviceChange(deviceId);
  }
}

/**
 * 🎯 ONVIF 自动获取 RTSP 流地址
 * 通过 ONVIF 协议从摄像机获取 RTSP 流地址
 */
async function fetchOnvifStreamUrl() {
  if (!form.value.cameraIp || !form.value.username || !form.value.password) {
    ElMessage.warning('请先填写摄像机IP、用户名和密码');
    return;
  }

  fetchingOnvifStream.value = true;

  try {
    // 解析 IP 和端口
    let ip = form.value.cameraIp;
    let port = parseInt(form.value.onvifPort, 10) || 80;

    // 如果 cameraIp 包含端口号，提取出来
    if (ip.includes(':')) {
      const parts = ip.split(':');
      ip = parts[0];
      port = parseInt(parts[1], 10) || port;
    }

    console.log('[ONVIF获取] 开始获取RTSP流地址...');
    console.log('[ONVIF获取] IP:', ip, '端口:', port, '模式: 手动(仅指定端口)');

    // 🎯 使用统一的 resolveRtsp 解析器（手动模式，仅用用户指定端口）
    const { resolveRtsp } = await import('@/utils/rtsp-resolver');
    const result = await resolveRtsp({
      manufacturer: form.value.brand || 'generic',
      host: ip,
      port: 554,
      username: form.value.username,
      password: form.value.password,
      onvifUri: form.value.protocol === 'onvif' ? form.value.onvifUrl : undefined,
      onvifPort: port,
      scanMode: false  // 🎯 手动模式：用户已明确指定端口，不遍历
    });

    if (result && result.uri) {
      form.value.streamUrl = result.uri;
      console.log('[ONVIF获取] ✅ 成功获取RTSP地址:', result.uri);
      ElMessage.success('成功获取RTSP地址: ' + result.uri);
    } else {
      ElMessage.error('无法自动获取RTSP地址，请手动输入');
    }
  } catch (error) {
    console.error('[ONVIF获取] 错误:', error);
    ElMessage.error('获取RTSP地址失败: ' + (error.message || error));
  } finally {
    fetchingOnvifStream.value = false;
  }
}

/**
 * 🎯 ONVIF 高级检测 - 检测所有服务路径并显示结果
 */
async function detectOnvifServices() {
  if (!form.value.cameraIp || !form.value.username || !form.value.password) {
    ElMessage.warning('请先填写摄像机IP、用户名和密码');
    return;
  }

  detectingOnvifServices.value = true;

  try {
    const { invoke } = await import('@tauri-apps/api/core');

    // 解析 IP 和端口
    let ip = form.value.cameraIp;
    let port = parseInt(form.value.onvifPort, 10) || 80;

    // 如果 cameraIp 包含端口号，提取出来
    if (ip.includes(':')) {
      const parts = ip.split(':');
      ip = parts[0];
      port = parseInt(parts[1], 10) || port;
    }

    console.log('[ONVIF检测] 开始检测ONVIF服务路径...');
    console.log('[ONVIF检测] IP:', ip, '端口:', port);

    // 调用 Tauri API 进行完整检测
    const result = await invoke('detect_onvif_services', {
      ip,
      port,
      username: form.value.username,
      password: form.value.password
    });

    console.log('[ONVIF检测] ✅ 检测完成:', result);

    // 保存检测结果
    onvifDetectionResult.value = result;
    showOnvifDetectionResult.value = true;

    // 如果有推荐的配置，自动应用
    if (result.recommended_config && result.recommended_config.confidence !== 'low') {
      ElMessage.success({
        message: `检测完成！找到 ${result.service_tests.filter(t => t.status === 'success').length} 个可用服务路径。置信度: ${result.recommended_config.confidence}`,
        duration: 3000
      });

      // 如果有RTSP流地址，自动填充
      if (result.rtsp_stream_url) {
        form.value.streamUrl = result.rtsp_stream_url;
        console.log('[ONVIF检测] 自动填充RTSP地址:', result.rtsp_stream_url);
      }
    } else {
      ElMessage.warning('检测完成，但未找到可靠的配置。请查看详细信息。');
    }
  } catch (error) {
    console.error('[ONVIF检测] 错误:', error);
    ElMessage.error(`检测失败: ${error.message || error}`);
  } finally {
    detectingOnvifServices.value = false;
  }
}

/**
 * 🎯 应用推荐的ONVIF配置
 */
function applyRecommendedConfig() {
  if (!onvifDetectionResult.value) {
    ElMessage.warning('没有可用的检测结果');
    return;
  }

  const result = onvifDetectionResult.value;

  // 应用RTSP流地址
  if (result.rtsp_stream_url) {
    form.value.streamUrl = result.rtsp_stream_url;
    console.log('[ONVIF检测] 已应用RTSP地址:', result.rtsp_stream_url);
  }

  // 关闭对话框
  showOnvifDetectionResult.value = false;

  ElMessage.success('已应用推荐配置！');
}

// ==================== Watch ====================

/**
 * 监听 ONVIF IP 地址和端口变化，自动构建 onvifUrl
 */
watch(
  [() => form.value.cameraIp, () => form.value.onvifPort],
  ([newIp, newPort]) => {
    // 只有当协议是 ONVIF 且用户手动输入了 IP 时才自动构建
    if (form.value.protocol === 'onvif' && newIp) {
      const oldUrl = form.value.onvifUrl;

      // 如果 onvifUrl 为空，或者包含旧的 IP 地址，则更新
      if (!oldUrl || !oldUrl.includes(newIp)) {
        const newUrl = `http://${newIp}:${newPort}/onvif/device_service`;
        form.value.onvifUrl = cleanUrl(newUrl);
        console.log('[AddSourceDialog] 自动更新 ONVIF URL:', form.value.onvifUrl);
      }
    }
  },
  { immediate: false }
);

</script>

<style scoped lang="scss">
@import '@/styles/variables.scss';

// 🎯 滚动条样式 mixin
@mixin custom-scrollbar {
  &::-webkit-scrollbar {
    width: 6px;
  }

  &::-webkit-scrollbar-track {
    background: #f1f1f1;
    border-radius: 3px;
  }

  &::-webkit-scrollbar-thumb {
    background: #888;
    border-radius: 3px;

    &:hover {
      background: #555;
    }
  }
}

// 全屏主弹窗：内容区占满剩余高度并可滚动
.add-source-fullscreen {
  :deep(.el-dialog__body) {
    height: calc(100vh - 56px);
    max-height: none;
    overflow-y: auto;
  }
}

// 🎯 全局弹窗样式控制
.add-source-dialog-wrapper {
  :deep(.el-dialog__body) {
    max-height: calc(90vh - 80px);
    overflow: hidden;
    padding: 6px 10px;
    @include custom-scrollbar;
  }

  :deep(.el-dialog__header) {
    padding: 5px 10px;
    margin: 0;
  }

  // 确保footer始终可见
  :deep(.el-dialog__footer) {
    position: sticky;
    bottom: 0;
    background: var(--el-bg-color);
    border-top: 1px solid var(--el-border-color-light);
    padding: 5px 10px;
    z-index: 10;
    box-shadow: 0 -2px 8px rgba(0, 0, 0, 0.1);
  }
}

.add-source-dialog {
  padding: 5px 8px;

  :deep(.el-form-item) {
    margin-bottom: 5px;
  }

  :deep(.el-form-item__label) {
    font-size: 11px;
    line-height: 1.2;
    padding-bottom: 1px;
  }

  :deep(.el-input__inner),
  :deep(.el-select .el-input__inner),
  :deep(.el-textarea__inner) {
    font-size: 11px;
    height: 26px;
  }

  :deep(.el-textarea__inner) {
    height: auto !important;
    min-height: 50px;
  }

  :deep(.el-button) {
    font-size: 11px;
    padding: 3px 8px;
  }

  :deep(.el-radio-button__inner) {
    font-size: 10px;
    padding: 2px 6px;
  }

  :deep(.el-tag) {
    font-size: 10px;
  }
}

.add-source-dialog {
  padding: 6px 10px;

  :deep(.el-form-item) {
    margin-bottom: 6px;
  }

  :deep(.el-form-item__label) {
    font-size: 12px;
    line-height: 1.3;
    padding-bottom: 1px;
  }

  :deep(.el-input__inner),
  :deep(.el-select .el-input__inner),
  :deep(.el-textarea__inner) {
    font-size: 12px;
    height: 30px;
  }

  :deep(.el-textarea__inner) {
    height: auto !important;
    min-height: 60px;
  }

  :deep(.el-button) {
    font-size: 12px;
    padding: 4px 10px;
  }

  :deep(.el-radio-button__inner) {
    font-size: 12px;
    padding: 4px 10px;
  }

  :deep(.el-tag) {
    font-size: 11px;
  }
}

.source-list-section {
  margin-bottom: 8px;

  .source-list-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 4px;

    h4 {
      margin: 0;
      font-size: 13px;
      color: var(--oem-text, #D6DFE9);
    }
  }

  .source-list-in-dialog {
    max-height: 200px;
    overflow-y: auto;
    padding-right: 4px;
    @include custom-scrollbar;

    .source-list-empty {
      padding: 6px 0;
      text-align: center;

      :deep(.el-empty) {
        padding: 6px 0;
      }

      :deep(.el-empty__image) {
        width: 32px;
      }

      :deep(.el-empty__description) {
        margin-top: 2px;
        font-size: 11px;
        color: var(--oem-text-dim, #7D8DA1);
      }
    }

    .source-list {
      display: flex;
      flex-direction: column;
      gap: 4px;

      .source-list-item {
        display: flex;
        justify-content: space-between;
        align-items: center;
        padding: 4px 8px;
        background: var(--oem-app-bg, #05070C);
        border-radius: 4px;
        border: 1px solid var(--oem-border, #1B2432);
        transition: all $transition-base;

        &:hover {
          border-color: var(--oem-primary, #3B82F6);
          box-shadow: 0 2px 6px rgba(59, 130, 246, 0.15);
        }

        .source-item-content {
          display: flex;
          align-items: center;
          gap: 6px;
          flex: 1;

          .source-item-info {
            display: flex;
            align-items: center;
            gap: 4px;

            .source-type-icon {
              font-size: $font-size-base;
            }

            .source-name {
              font-weight: 500;
              font-size: 12px;
              color: var(--oem-text, #D6DFE9);
            }
          }

          .source-item-status {
            display: flex;
            align-items: center;
            gap: 4px;

            .status-dot {
              width: 6px;
              height: 6px;
              border-radius: 50%;
              background: #6b7280;

              &.online {
                background: #4ade80;
                box-shadow: 0 0 6px rgba(74, 222, 128, 0.4);
              }
            }

            .status-text {
              font-size: 11px;
              color: var(--oem-text-dim, #7D8DA1);
            }
          }
        }

        .source-item-actions {
          display: flex;
          gap: 3px;
        }
      }
    }
  }
}

.add-source-section {
  h4 {
    margin: 0 0 6px 0;
    font-size: 13px;
    color: var(--oem-text, #D6DFE9);
  }

  .source-type-selector-grouped {
    display: flex;
    flex-direction: row;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 8px;
    padding: 6px 10px;
    background: var(--oem-panel-bg, #0A0F18);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 6px;

    .source-type-group {
      display: contents;
    }

    .group-items {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 6px;

      .source-type-option {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 4px;
        padding: 4px 10px;
        border: 1px solid var(--oem-border, #1B2432);
        border-radius: 4px;
        cursor: pointer;
        transition: all $transition-base;
        background: var(--oem-app-bg, #05070C);

        &:hover {
          border-color: var(--oem-primary, #3B82F6);
          transform: translateY(-1px);
          box-shadow: 0 2px 6px rgba(59, 130, 246, 0.2);
        }

        &.active {
          border-color: var(--oem-primary, #3B82F6);
          background: rgba(59, 130, 246, 0.12);

          .type-icon {
            color: var(--oem-primary, #3B82F6);
          }

          .type-label {
            color: var(--oem-primary, #3B82F6);
            font-weight: 600;
          }
        }

        .type-icon {
          font-size: 14px;
          line-height: 1;
          color: var(--oem-text-dim, #7D8DA1);
          transition: color $transition-base;
        }

        .type-label {
          font-size: 11px;
          color: var(--oem-text, #D6DFE9);
          white-space: nowrap;
          transition: color $transition-base;
        }
      }
    }
  }

  .source-form-container {
    padding: 8px 10px;
    background: var(--oem-panel-bg, #0A0F18);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 6px;

    .empty-tip {
      display: flex;
      align-items: center;
      gap: 4px;
      padding: 4px 8px;
      background: rgba(234, 179, 8, 0.1);
      border-left: 3px solid #eab308;
      border-radius: 4px;
      color: var(--oem-text-dim, #7D8DA1);
      font-size: $font-size-sm;
      margin-bottom: 6px;
    }

    // 设备选项样式
    :deep(.device-option) {
      display: flex;
      flex-direction: column;
      gap: 2px;
      width: 100%;

      .device-name {
        font-size: $font-size-base;
        color: var(--oem-text, #D6DFE9);
        font-weight: 500;
      }

      .device-info {
        display: flex;
        align-items: center;
        gap: 6px;

        .device-resolution {
          font-size: $font-size-sm;
          color: var(--oem-text-dim, #7D8DA1);
        }
      }
    }

    .file-name {
      margin-left: 10px;
      color: var(--oem-primary, #3B82F6);
      font-size: $font-size-sm;
    }

    // 跨网段扫描配置样式
    .cross-subnet-config {
      margin-top: 6px;
      padding: 8px;
      background: rgba(59, 130, 246, 0.05);
      border-radius: 6px;
      border: 1px dashed var(--oem-border, #1B2432);

      :deep(.el-alert) {
        margin-bottom: 6px;
      }

      :deep(.el-textarea__inner) {
        font-family: 'Consolas', 'Monaco', monospace;
        font-size: $font-size-sm;
      }
    }

    // 网络摄像机扫描容器
    .simple-scan-container {
      display: flex;
      flex-direction: column;
      gap: 8px;

      .scan-mode-selector {
        display: flex;
        align-items: center;
        gap: 6px;

        :deep(.el-radio-button__inner) {
          font-size: 11px;
          padding: 3px 8px;
        }
      }

      .quick-scan-section {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 4px;
        padding: 12px 14px;
        background: var(--oem-panel-bg-2, #0E1522);
        border: 1px dashed var(--oem-border, #1B2432);
        border-radius: 6px;

        .scan-icon {
          font-size: 24px;
          line-height: 1;
        }

        .scan-title {
          font-size: 13px;
          font-weight: 600;
          color: var(--oem-text, #D6DFE9);
        }

        .scan-description {
          font-size: 11px;
          color: var(--oem-text-dim, #7D8DA1);
        }

        .quick-scan-btn {
          margin-top: 2px;
          min-width: 120px;
        }
      }

      .discovered-cameras-section {
        display: flex;
        flex-direction: column;
        gap: 6px;

        .section-header {
          display: flex;
          justify-content: space-between;
          align-items: center;
          font-size: 12px;
          font-weight: 600;
          color: var(--oem-text, #D6DFE9);
        }

        .discovered-cameras-table {
          border: 1px solid var(--oem-border, #1B2432);
          border-radius: 4px;
          overflow: hidden;
        }
      }

      .manual-add-section {
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 6px;
        padding: 4px 0;
        font-size: 11px;
        color: var(--oem-text-dim, #7D8DA1);
        border-top: 1px dashed var(--oem-border, #1B2432);
      }

      .manual-input-form {
        display: flex;
        flex-direction: column;
        gap: 3px;
        padding: 8px 10px;
        background: var(--oem-panel-bg-2, #0E1522);
        border: 1px solid var(--oem-border, #1B2432);
        border-radius: 6px;
      }
    }

    // 摄像机扫描区域样式
    .camera-scan-section {
      margin-bottom: 6px;

      .scan-header {
        display: flex;
        justify-content: space-between;
        align-items: center;
        margin-bottom: 4px;

        .scan-label {
          font-weight: 500;
          font-size: 12px;
          color: var(--oem-text, #D6DFE9);
        }
      }

      .discovered-cameras-list {
        display: flex;
        flex-direction: column;
        gap: 4px;
        max-height: 100px;
        overflow: hidden;
        @include custom-scrollbar;
      }

      .discovered-camera-item {
        display: flex;
        justify-content: space-between;
        align-items: center;
        padding: 4px 8px;
        background: var(--oem-app-bg, #05070C);
        border: 1px solid var(--oem-border, #1B2432);
        border-radius: 4px;
        cursor: pointer;
        transition: all $transition-base;

        &:hover {
          border-color: var(--oem-primary, #3B82F6);
          background: rgba(59, 130, 246, 0.06);
        }

        &.selected {
          border-color: var(--oem-primary, #3B82F6);
          background: rgba(59, 130, 246, 0.1);
        }

        .camera-info {
          display: flex;
          align-items: center;
          gap: 6px;

          .camera-icon {
            width: 16px;
            height: 16px;
            color: var(--oem-primary, #3B82F6);
          }

          .camera-details {
            display: flex;
            flex-direction: column;
            gap: 1px;

            .camera-name {
              font-weight: 500;
              font-size: 12px;
              color: var(--oem-text, #D6DFE9);
            }

            .camera-ip {
              font-size: $font-size-sm;
              color: var(--oem-text-dim, #7D8DA1);
            }

            .camera-port {
              font-size: $font-size-sm;
              color: var(--oem-text-dim, #7D8DA1);
            }
          }
        }

        .camera-actions {
          display: flex;
          gap: 4px;
        }
      }

      .empty-scan {
        padding: 10px;
        text-align: center;
      }

      .scan-error {
        display: flex;
        align-items: center;
        gap: 4px;
        padding: 4px 8px;
        background: rgba(239, 68, 68, 0.1);
        border-radius: 4px;
        color: #ef4444;
        font-size: $font-size-sm;
        margin-top: 4px;
      }
    }

    .rtsp-url-templates {
      margin-top: 6px;

      .template-label {
        font-size: 11px;
        color: var(--oem-text-dim, #7D8DA1);
        margin-bottom: 3px;
      }

      :deep(.el-button-group) {
        display: flex;
        flex-wrap: wrap;
        gap: 3px;

        .el-button {
          flex: 0 0 auto;
        }
      }
    }

    .onvif-examples {
      margin-top: 6px;

      .example-label {
        font-size: 11px;
        color: var(--oem-text-dim, #7D8DA1);
        margin-bottom: 3px;
      }

      :deep(.el-button-group) {
        display: flex;
        flex-wrap: wrap;
        gap: 3px;

        .el-button {
          flex: 0 0 auto;
        }
      }
    }
  }
}

// 高级搜索内嵌容器样式
.advanced-search-container {
  height: 300px;
  margin-bottom: 10px;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  overflow: hidden;

  :deep(.camera-discovery-panel) {
    height: 100%;

    .main-container {
      height: 100%;
    }
  }
}

// 🎯 ONVIF 检测结果对话框样式
.onvif-detection-result {
  .card-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-weight: 600;
    font-size: 13px;
  }

  code {
    font-family: 'Courier New', monospace;
    font-size: 11px;
    background: var(--oem-app-bg, #05070C);
    border: 1px solid var(--oem-border, #1B2432);
    padding: 1px 4px;
    border-radius: 3px;
    color: #E96900;
  }

  .test-summary {
    display: flex;
    gap: 6px;
  }

  .profile-list {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  :deep(.el-descriptions__label) {
    font-weight: 600;
    width: 100px;
    font-size: 12px;
  }

  :deep(.el-descriptions__content) {
    font-size: 12px;
  }

  :deep(.el-table) {
    font-size: 11px;

    .el-table__cell {
      padding: 4px 3px;
    }

    // 统一表格边框颜色
    border-color: var(--oem-border, #1B2432) !important;

    .el-table__border-left,
    .el-table__border-right {
      background-color: var(--oem-border, #1B2432) !important;
    }

    .el-table__row,
    .el-table__header {
      border-bottom-color: var(--oem-border, #1B2432) !important;
    }

    th,
    td {
      border-right-color: var(--oem-border, #1B2432) !important;
      border-bottom-color: var(--oem-border, #1B2432) !important;
    }
  }

  :deep(.el-card__body) {
    padding: 6px;
  }

  :deep(.el-alert) {
    padding: 4px 6px;
  }
}

// 移除旧的对话框样式
.remove-old-dialog-style {
  display: none;
}
</style>
