const crypto = require('crypto');
const { CONFIG } = require('./state');

class DataStore {
  constructor() {
    this.users = new Map();
    this.students = new Map();
    this.classes = new Map();
    this.tasks = new Map();
    this.submissions = [];
    this.sessions = new Map();
    this.evaluations = [];
    this.visionResults = [];
    this.reports = new Map();
    this.trainings = new Map();
    this.examResults = [];
    this.chatMessages = new Map();
    this.learningRecords = new Map();
    this.feedbackSamples = [];
    this.trainingJobs = null;
    this.onlineLearningProc = null;
    this.onlineLearningPort = null;

    this.loadData();
  }

  loadData() {
    try {
      this.users.set('admin', {
        id: 'admin',
        username: 'admin',
        password: this.hashPassword('admin123'),
        role: 'admin',
        name: '管理员',
        createdAt: new Date().toISOString()
      });

      this.users.set('teacher1', {
        id: 'teacher1',
        username: 'teacher1',
        password: this.hashPassword('teacher123'),
        role: 'teacher',
        name: '张老师',
        classIds: ['class001'],
        createdAt: new Date().toISOString()
      });

      this.classes.set('class001', {
        id: 'class001',
        name: '新能源汽车维修 1 班',
        teacherId: 'teacher1',
        studentCount: 30,
        createdAt: new Date().toISOString()
      });

      for (let i = 1; i <= 5; i++) {
        const studentId = `stu${String(i).padStart(3, '0')}`;
        this.students.set(studentId, {
          id: studentId,
          name: `学生${i}`,
          classId: 'class001',
          studentNo: `2024${String(i).padStart(4, '0')}`,
          createdAt: new Date().toISOString()
        });
      }

      console.log('✓ 默认数据加载完成');
    } catch (error) {
      console.error('数据加载失败:', error);
    }
  }

  hashPassword(password) {
    return crypto.createHash('sha256').update(password + CONFIG.secretKey).digest('hex');
  }

  authenticate(username, password) {
    const user = this.users.get(username);
    if (!user) return null;

    const hashedPassword = this.hashPassword(password);
    if (user.password !== hashedPassword) return null;

    const sessionId = crypto.randomBytes(32).toString('hex');
    this.sessions.set(sessionId, {
      userId: user.id,
      username: user.username,
      role: user.role,
      createdAt: Date.now()
    });

    return {
      sessionId,
      user: {
        id: user.id,
        username: user.username,
        role: user.role,
        name: user.name
      }
    };
  }

  validateSession(sessionId) {
    const session = this.sessions.get(sessionId);
    if (!session) return null;

    if (Date.now() - session.createdAt > CONFIG.sessionTimeout) {
      this.sessions.delete(sessionId);
      return null;
    }

    return session;
  }

  getUsers() {
    return Array.from(this.users.values()).map(u => ({
      id: u.id,
      username: u.username,
      role: u.role,
      name: u.name,
      createdAt: u.createdAt
    }));
  }

  getClasses() {
    return Array.from(this.classes.values());
  }

  getStudents(classId = null) {
    let students = Array.from(this.students.values());
    if (classId) {
      students = students.filter(s => s.classId === classId);
    }
    return students;
  }

  getTasks(classId = null) {
    let tasks = Array.from(this.tasks.values());
    if (classId) {
      tasks = tasks.filter(t => t.classId === classId);
    }
    return tasks;
  }

  saveEvaluation(data) {
    const evaluation = {
      id: crypto.randomBytes(16).toString('hex'),
      timestamp: new Date().toISOString(),
      ...data
    };
    this.evaluations.push(evaluation);
    if (this.evaluations.length > 1000) {
      this.evaluations.shift();
    }
    return evaluation;
  }

  getEvaluations(studentId = null, limit = 100) {
    let results = [...this.evaluations].reverse();
    if (studentId) {
      results = results.filter(e => e.studentId === studentId);
    }
    return results.slice(0, limit);
  }

  saveVisionResult(data) {
    const result = {
      id: crypto.randomBytes(16).toString('hex'),
      timestamp: new Date().toISOString(),
      ...data
    };
    this.visionResults.push(result);
    if (this.visionResults.length > 500) {
      this.visionResults.shift();
    }
    return result;
  }

  getVisionHistory(studentId = null, limit = 100) {
    let results = [...this.visionResults].reverse();
    if (studentId) {
      results = results.filter(r => r.studentId === studentId);
    }
    return results.slice(0, limit);
  }

  saveFeedbackSample(data) {
    const sample = {
      id: data.id || crypto.randomBytes(16).toString('hex'),
      timestamp: data.timestamp || new Date().toISOString(),
      ...data,
    };
    this.feedbackSamples.push(sample);
    if (this.feedbackSamples.length > 2000) {
      this.feedbackSamples.shift();
    }
    return sample;
  }

  getFeedbackSamples(filter = {}, limit = 100) {
    let results = [...this.feedbackSamples].reverse();
    if (filter.type) {
      results = results.filter(r => r.annotationType === filter.type);
    }
    if (filter.mode) {
      results = results.filter(r => r.mode === filter.mode);
    }
    return results.slice(0, limit);
  }

  getFeedbackStats() {
    const stats = { total: this.feedbackSamples.length, byType: {}, byClass: {} };
    for (const s of this.feedbackSamples) {
      stats.byType[s.annotationType] = (stats.byType[s.annotationType] || 0) + 1;
      for (const det of (s.correctedDetections || [])) {
        const label = det.label || det.class || 'unknown';
        stats.byClass[label] = (stats.byClass[label] || 0) + 1;
      }
    }
    return stats;
  }

  getStudentByIdentity(studentId = null, studentNo = null) {
    if (studentId) {
      const s = this.students.get(studentId);
      if (s) return s;
    }
    if (studentNo) {
      for (const s of this.students.values()) {
        if (s.studentNo === studentNo) return s;
      }
    }
    return null;
  }

  getStudentTasks(studentId = null) {
    if (!studentId) return [];
    const student = this.students.get(studentId);
    if (!student) return [];
    return Array.from(this.tasks.values()).filter(t => !t.classId || t.classId === student.classId);
  }

  getChatMessages(studentId) {
    return this.chatMessages.get(studentId) || [];
  }

  addChatMessage(studentId, msg) {
    if (!this.chatMessages.has(studentId)) this.chatMessages.set(studentId, []);
    const list = this.chatMessages.get(studentId);
    list.push({ id: crypto.randomBytes(8).toString('hex'), timestamp: new Date().toISOString(), ...msg });
    if (list.length > 500) list.shift();
    return list[list.length - 1];
  }

  getLearningRecords(studentId) {
    return this.learningRecords.get(studentId) || [];
  }

  addLearningRecord(studentId, record) {
    if (!this.learningRecords.has(studentId)) this.learningRecords.set(studentId, []);
    const list = this.learningRecords.get(studentId);
    list.push({ id: crypto.randomBytes(8).toString('hex'), timestamp: new Date().toISOString(), ...record });
    if (list.length > 1000) list.shift();
    return list[list.length - 1];
  }

  addTask(data) {
    const id = data.id || crypto.randomBytes(8).toString('hex');
    const task = { id, createdAt: new Date().toISOString(), ...data };
    this.tasks.set(id, task);
    return task;
  }

  updateTask(id, data) {
    const existing = this.tasks.get(id);
    if (!existing) return null;
    const updated = { ...existing, ...data, id, updatedAt: new Date().toISOString() };
    this.tasks.set(id, updated);
    return updated;
  }

  deleteTask(id) {
    return this.tasks.delete(id);
  }

  getReports(studentId = null) {
    let reports = Array.from(this.reports.values());
    if (studentId) reports = reports.filter(r => r.studentId === studentId);
    return reports;
  }

  addReport(data) {
    const id = data.id || crypto.randomBytes(8).toString('hex');
    const report = { id, status: 'pending', createdAt: new Date().toISOString(), ...data };
    this.reports.set(id, report);
    return report;
  }

  updateReport(id, data) {
    const existing = this.reports.get(id);
    if (!existing) return null;
    const updated = { ...existing, ...data, id, updatedAt: new Date().toISOString() };
    this.reports.set(id, updated);
    return updated;
  }

  deleteReport(id) {
    return this.reports.delete(id);
  }

  getTrainings(studentId = null) {
    let trainings = Array.from(this.trainings.values());
    if (studentId) trainings = trainings.filter(t => t.studentId === studentId);
    return trainings;
  }

  addTraining(data) {
    const id = data.id || crypto.randomBytes(8).toString('hex');
    const training = { id, status: 'created', createdAt: new Date().toISOString(), ...data };
    this.trainings.set(id, training);
    return training;
  }

  updateTraining(id, data) {
    const existing = this.trainings.get(id);
    if (!existing) return null;
    const updated = { ...existing, ...data, id, updatedAt: new Date().toISOString() };
    this.trainings.set(id, updated);
    return updated;
  }

  deleteTraining(id) {
    return this.trainings.delete(id);
  }

  getExamResults() {
    return [...this.examResults].reverse();
  }

  addExamResult(data) {
    const result = { id: crypto.randomBytes(8).toString('hex'), timestamp: new Date().toISOString(), ...data };
    this.examResults.push(result);
    if (this.examResults.length > 1000) this.examResults.shift();
    return result;
  }
}

const dataStore = new DataStore();

module.exports = { DataStore, dataStore };
