/**
 * 统一协议类型定义
 *
 * 此文件由 protocol/schema.json 生成，是 Rust/JS/TS 的 single source of truth
 * 修改协议时请先更新 schema.json，然后同步更新此文件
 */

export interface ServiceInfo {
  name: string
  status: 'Running' | 'Stopped' | 'Starting' | 'Error'
  port: number | null
  pid: number | null
  description: string
  protocol: string | null
}

export interface StreamInfo {
  stream_id: string
  mode: 'tcp' | 'rtmp' | 'webrtc' | 'flv'
  tcp_url: string | null
  mjpeg_url: string | null
  flv_url: string | null
  ws_flv_url: string | null
  webrtc_url: string | null
  port: number | null
  teacher_ip: string | null
  status: string
}

export interface LiveStreamEvent {
  mode: 'tcp' | 'rtmp' | 'webrtc' | 'flv'
  streamInfo: StreamInfo
}

export interface LiveStreamStoppedEvent {
  stream_id: string
}

export type SignalingMessageType =
  | 'JoinRoom'
  | 'LeaveRoom'
  | 'Offer'
  | 'Answer'
  | 'IceCandidate'
  | 'PeerJoined'
  | 'PeerLeft'

export interface SignalingMessageBase {
  type: SignalingMessageType
  room_id: string
}

export interface JoinRoomMessage extends SignalingMessageBase {
  type: 'JoinRoom'
  peer_id: string
}

export interface LeaveRoomMessage extends SignalingMessageBase {
  type: 'LeaveRoom'
  peer_id: string
}

export interface OfferMessage extends SignalingMessageBase {
  type: 'Offer'
  from: string
  to: string
  sdp: string
}

export interface AnswerMessage extends SignalingMessageBase {
  type: 'Answer'
  from: string
  to: string
  sdp: string
}

export interface IceCandidateMessage extends SignalingMessageBase {
  type: 'IceCandidate'
  from: string
  to: string
  candidate: Record<string, unknown>
}

export interface PeerJoinedMessage extends SignalingMessageBase {
  type: 'PeerJoined'
  peer_id: string
  name: string
}

export interface PeerLeftMessage extends SignalingMessageBase {
  type: 'PeerLeft'
  peer_id: string
}

export type SignalingMessage =
  | JoinRoomMessage
  | LeaveRoomMessage
  | OfferMessage
  | AnswerMessage
  | IceCandidateMessage
  | PeerJoinedMessage
  | PeerLeftMessage

export interface PeerInfo {
  id: string
  name: string
  joined_at: number
  window_label: string | null
}

export interface DiscoveryPacket {
  type: 'DISCOVERY'
  role: 'teacher' | 'student' | 'server'
  ip: string
  port: number
  name: string
  timestamp: number
}
