const path = require('path');
const fs = require('fs');
const { sendJSON, serveStaticFile } = require('../lib/utils');

module.exports = async function (req, res, pathname, url, extra) {
  const webDir = path.join(__dirname, '..', 'web');
  let filePath;

  if (pathname === '/mobile-cast' || pathname === '/mobile-cast/') {
    filePath = path.join(webDir, 'mobile-cast.html');
  } else if (pathname === '/favicon.ico') {
    filePath = path.join(webDir, 'favicon.svg');
  } else if (pathname === '/' || pathname === '/web' || pathname === '/web/') {
    filePath = path.join(webDir, 'index.html');
  } else if (pathname.startsWith('/web/')) {
    const relativePath = pathname.slice(5);
    filePath = path.join(webDir, relativePath);
  } else {
    const relativePath = pathname.startsWith('/') ? pathname.slice(1) : pathname;
    filePath = path.join(webDir, relativePath);
  }

  const resolvedPath = path.resolve(filePath);
  if (!resolvedPath.startsWith(path.resolve(webDir))) {
    sendJSON(res, { error: 'Forbidden' }, 403);
    return true;
  }

  console.log(`[静态文件] ${pathname} -> ${resolvedPath}`);
  serveStaticFile(res, resolvedPath);
  return true;
};
