const crypto = require('crypto');
const fs = require('fs');
const os = require('os');
const path = require('path');

const certPath = path.join(__dirname, 'certs', 'cert.pem');
const keyPath = path.join(__dirname, 'certs', 'key.pem');

console.log('=== Certificate Analysis ===\n');

const certPem = fs.readFileSync(certPath, 'utf8');
const keyPem = fs.readFileSync(keyPath, 'utf8');

try {
  const x509 = new crypto.X509Certificate(certPem);
  console.log('Subject:', x509.subject);
  console.log('Issuer:', x509.issuer);
  console.log('Not Before:', x509.validFrom);
  console.log('Not After:', x509.validTo);
  console.log('SAN:', x509.subjectAltName || '(none)');
  console.log('');
  console.log('Key Usage:', x509.keyUsage || '(none)');
  console.log('Extended Key Usage:', x509.extendedKeyUsage || '(none)');
  console.log('Fingerprint:', x509.fingerprint);
  console.log('');
} catch (e) {
  console.error('Error parsing certificate:', e.message);
}

console.log('\n=== Network Interfaces ===\n');
const interfaces = os.networkInterfaces();
for (const [name, addrs] of Object.entries(interfaces)) {
  for (const addr of addrs) {
    if (addr.family === 'IPv4') {
      console.log(`${name}: ${addr.address} (internal: ${addr.internal})`);
    }
  }
}

console.log('\n=== Checking SAN coverage ===\n');
try {
  const x509 = new crypto.X509Certificate(certPem);
  const san = x509.subjectAltName || '';
  const addresses = [];
  for (const [name, addrs] of Object.entries(interfaces)) {
    for (const addr of addrs) {
      if (addr.family === 'IPv4' && !addr.internal) {
        addresses.push(addr.address);
        if (san.includes(addr.address)) {
          console.log(`  OK: ${addr.address} is in SAN`);
        } else {
          console.log(`  MISSING: ${addr.address} is NOT in SAN`);
        }
      }
    }
  }
  if (san.includes('localhost')) console.log('  OK: localhost is in SAN');
  else console.log('  MISSING: localhost is NOT in SAN');
  if (san.includes('127.0.0.1')) console.log('  OK: 127.0.0.1 is in SAN');
  else console.log('  MISSING: 127.0.0.1 is NOT in SAN');
} catch (e) {
  console.error(e.message);
}
