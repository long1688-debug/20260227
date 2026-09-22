export type HardwareDecodeType = 'auto' | 'mediacodec' | 'none';
export type HardwareEncodeType = 'auto' | 'mediacodec' | 'none';
export type NetworkQuality = 'good' | 'fair' | 'poor' | 'offline' | 'unknown';
export type LiveMode = 'flv' | 'ws-flv' | 'webrtc' | 'mjpeg' | 'tcp' | 'h264_tcp';
export type AnnotationTool = 'select' | 'pen' | 'highlighter' | 'eraser';

export interface ReceiverConfig {
  server_ip: string;
  server_port: number;
  receiver_id: string;
  auto_start: boolean;
  allow_remote_desktop: boolean;
  show_camera_on_start: boolean;
  hardware_decode: HardwareDecodeType;
  hardware_encode: HardwareEncodeType;
  auto_discover: boolean;
  discovered_server_ip: string | null;
  discovered_server_port: number | null;
}

export interface CapabilityState {
  camera: boolean;
  remoteDesktop: boolean;
  audio: boolean;
  handRaise: boolean;
}

export interface SignalingMessage {
  type: string;
  receiverId?: string;
  name?: string;
  capabilities?: CapabilityState;
  timestamp?: number;
  [key: string]: unknown;
}

export interface ToolbarPosition {
  x: number;
  y: number;
}

export interface NetworkQualityReport {
  quality: NetworkQuality;
  receiverId: string;
  timestamp: number;
}

export const DEFAULT_CONFIG: ReceiverConfig = {
  server_ip: '127.0.0.1',
  server_port: 8080,
  receiver_id: 'R001',
  auto_start: false,
  allow_remote_desktop: false,
  show_camera_on_start: false,
  hardware_decode: 'auto',
  hardware_encode: 'auto',
  auto_discover: true,
  discovered_server_ip: null,
  discovered_server_port: null,
};
