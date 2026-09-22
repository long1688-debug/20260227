const streamRegistry = new Map();

let nextId = 1;
function generateStreamId() {
  const id = `stream_${nextId}_${Date.now()}`;
  nextId++;
  return id;
}

function register(sourceId, stream) {
  if (!stream) {return;}
  if (!streamRegistry.has(sourceId)) {
    streamRegistry.set(sourceId, stream);
  }
}

function get(sourceId) {
  return streamRegistry.get(sourceId) || null;
}

function unregister(sourceId) {
  streamRegistry.delete(sourceId);
}

function getAll() {
  return Object.fromEntries(streamRegistry.entries());
}

export default {
  generateStreamId,
  register,
  get,
  unregister,
  getAll
};
