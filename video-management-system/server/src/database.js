const fs = require('fs');
const path = require('path');
const { v4: uuidv4 } = require('uuid');

const dataDir = path.join(__dirname, '..', 'data');
const dbFile = path.join(dataDir, 'db.json');

if (!fs.existsSync(dataDir)) {
  fs.mkdirSync(dataDir, { recursive: true });
}

const defaultData = {
  users: [],
  media_resources: [],
  media_categories: [],
  courseware: [],
  courseware_categories: [],
  live_channels: [],
  live_categories: [],
  recording_tasks: [],
  course_schedule: [],
  subjects: [],
  grades: [],
  devices: [],
  rooms: [],
  organizations: [],
  system_params: [],
  transcode_tasks: [],
  upload_tasks: []
};

function loadDB() {
  if (fs.existsSync(dbFile)) {
    return JSON.parse(fs.readFileSync(dbFile, 'utf8'));
  }
  return defaultData;
}

function saveDB(data) {
  fs.writeFileSync(dbFile, JSON.stringify(data, null, 2));
}

function initDB() {
  const db = loadDB();

  if (db.users.length === 0) {
    const bcrypt = require('bcryptjs');
    const hashedPassword = bcrypt.hashSync('admin123', 10);
    db.users.push({
      id: uuidv4(),
      username: 'admin',
      password: hashedPassword,
      real_name: '系统管理员',
      role: 'admin',
      status: 'active',
      created_at: new Date().toISOString()
    });
    saveDB(db);
    console.log('✓ 初始化管理员账号: admin / admin123');
  }

  return db;
}

module.exports = {
  loadDB,
  saveDB,
  initDB,
  uuidv4
};
