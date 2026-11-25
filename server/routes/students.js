const { sendJSON, parseBody } = require('../lib/utils');
const { dataStore } = require('../lib/data-store');

module.exports = async function (req, res, pathname, url, extra) {
  if (pathname === '/api/students' && req.method === 'GET') {
    const classId = url.searchParams.get('classId');
    sendJSON(res, { success: true, data: dataStore.getStudents(classId) });
    return true;
  }

  if (pathname === '/api/students' && req.method === 'POST') {
    const body = await parseBody(req);
    const studentId = body.id || `stu_${Date.now()}`;
    const newStudent = {
      id: studentId,
      name: body.name,
      classId: body.classId,
      studentNo: body.studentNo,
      createdAt: new Date().toISOString()
    };
    dataStore.students.set(studentId, newStudent);
    sendJSON(res, { success: true, data: newStudent });
    return true;
  }

  if (pathname.startsWith('/api/students/') && pathname.endsWith('/kick') && req.method === 'POST') {
    sendJSON(res, { success: true, message: '学生已踢出' });
    return true;
  }

  if (pathname.startsWith('/api/students/') && pathname.endsWith('/hand') && req.method === 'POST') {
    const body = await parseBody(req);
    sendJSON(res, { success: true, raised: body.raised });
    return true;
  }

  if (pathname.startsWith('/api/students/') && pathname.endsWith('/answer') && req.method === 'POST') {
    sendJSON(res, { success: true, message: '已回应举手' });
    return true;
  }

  if (pathname.startsWith('/api/students/') && req.method === 'PUT') {
    const studentId = pathname.split('/')[3];
    const body = await parseBody(req);
    const student = dataStore.students.get(studentId);
    if (student) {
      const updated = { ...student, ...body };
      dataStore.students.set(studentId, updated);
      sendJSON(res, { success: true, data: updated });
    } else {
      sendJSON(res, { success: false, message: '学生不存在' }, 404);
    }
    return true;
  }

  if (pathname.startsWith('/api/students/') && req.method === 'DELETE') {
    const studentId = pathname.split('/')[3];
    if (dataStore.students.delete(studentId)) {
      sendJSON(res, { success: true, message: '删除成功' });
    } else {
      sendJSON(res, { success: false, message: '学生不存在' }, 404);
    }
    return true;
  }

  if (pathname === '/api/students/me' && req.method === 'GET') {
    const sid = url.searchParams.get('studentId') || req.headers['x-student-id'] || null;
    const sno = url.searchParams.get('studentNo') || req.headers['x-student-no'] || null;
    const student = dataStore.getStudentByIdentity(sid, sno);
    if (student) {
      sendJSON(res, { success: true, data: { ...student } });
    } else {
      sendJSON(res, { success: true, data: { studentId: sid || 'me', name: '当前学生', classId: null, studentNo: sno || null } });
    }
    return true;
  }

  if (pathname === '/api/students/me/tasks' && req.method === 'GET') {
    const sid = url.searchParams.get('studentId') || req.headers['x-student-id'] || null;
    sendJSON(res, { success: true, data: dataStore.getStudentTasks(sid) });
    return true;
  }

  if (pathname === '/api/students/me/chat-messages' && req.method === 'GET') {
    const sid = url.searchParams.get('studentId') || req.headers['x-student-id'] || null;
    sendJSON(res, { success: true, data: sid ? dataStore.getChatMessages(sid) : [] });
    return true;
  }

  if (pathname === '/api/students/me/records' && req.method === 'GET') {
    const sid = url.searchParams.get('studentId') || req.headers['x-student-id'] || null;
    sendJSON(res, { success: true, data: sid ? dataStore.getLearningRecords(sid) : [] });
    return true;
  }

  return false;
};
