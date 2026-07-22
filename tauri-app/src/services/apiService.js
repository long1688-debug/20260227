/**
 * API 服务 - 连接后端服务器
 */

// 动态获取基础URL，优先使用环境变量或构建时配置
// Vite 会在构建时将 import.meta.env 替换为静态值
const BASE_URL = import.meta.env.VITE_APP_API_BASE_URL || 
                (window.location.hostname === 'localhost' || window.location.hostname === '127.0.0.1' ?
                  `http://${window.location.hostname}:8080` :
                  `${window.location.protocol}//${window.location.hostname}:${window.location.port || 8080}`);

export default {
  async get(url) {
    const response = await fetch(`${BASE_URL}${url}`);
    if (!response.ok) {
      throw new Error(`HTTP error! status: ${response.status}`);
    }
    return response.json();
  },
  
  async post(url, data) {
    const response = await fetch(`${BASE_URL}${url}`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify(data),
    });
    
    if (!response.ok) {
      throw new Error(`HTTP error! status: ${response.status}`);
    }
    return response.json();
  },
  
  async put(url, data) {
    const response = await fetch(`${BASE_URL}${url}`, {
      method: 'PUT',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify(data),
    });
    
    if (!response.ok) {
      throw new Error(`HTTP error! status: ${response.status}`);
    }
    return response.json();
  },
  
  async delete(url) {
    const response = await fetch(`${BASE_URL}${url}`, {
      method: 'DELETE',
    });
    
    if (!response.ok) {
      throw new Error(`HTTP error! status: ${response.status}`);
    }
    return response.json();
  },

  // ==================== 学生管理 API ====================
  async getRemoteDesktopStatus(studentId) {
    return this.get(`/api/students/${studentId}/remote-desktop/status`)
  },
  async getRemoteDesktopUrl(studentId) {
    return this.get(`/api/students/${studentId}/remote-desktop/url`)
  },
  async getCameraUrl(studentId) {
    return this.get(`/api/students/${studentId}/camera/url`)
  },
  async toggleRemoteDesktop(studentId, enabled) {
    return this.post(`/api/students/${studentId}/remote-desktop/toggle`, { enabled })
  },
  async toggleCamera(studentId, enabled) {
    return this.post(`/api/students/${studentId}/camera/toggle`, { enabled })
  },
  async toggleAudio(studentId, enabled) {
    return this.post(`/api/students/${studentId}/audio/toggle`, { enabled })
  },
  async getAllRemoteDesktopStatus() {
    return this.get('/api/students/remote-desktop/status')
  },
  async forceRemoteDesktop(studentId) {
    return this.post(`/api/students/${studentId}/remote-desktop/force`)
  },

  // ==================== 字幕管理 API ====================
  async getSubtitles(recordingId) {
    return this.get(`/api/subtitles/${recordingId}`)
  },
  async saveSubtitle(subtitle) {
    return this.post('/api/subtitles', subtitle)
  },
  async updateSubtitle(id, subtitle) {
    return this.put(`/api/subtitles/${id}`, subtitle)
  },
  async deleteSubtitle(id) {
    return this.delete(`/api/subtitles/${id}`)
  },
  async exportSubtitles(recordingId, format) {
    return this.get(`/api/subtitles/${recordingId}/export?format=${format}`)
  },

  // ==================== 录制管理 API ====================
  async getRecordings() {
    return this.get('/api/recordings')
  },
  async deleteRecording(id) {
    return this.delete(`/api/recordings/${id}`)
  }
};
