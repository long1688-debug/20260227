const net = require('net');

const port = 5181;
const server = net.createServer();

server.on('error', (err) => {
  if (err.code === 'EADDRINUSE') {
    console.log(`Port ${port} is already in use`);
  } else {
    console.log(`Error: ${err.message}`);
  }
  process.exit(1);
});

server.on('listening', () => {
  console.log(`Port ${port} is free`);
  server.close();
  process.exit(0);
});

server.listen(port);
