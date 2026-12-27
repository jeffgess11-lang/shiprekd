const http = require("http");
const fs = require("fs");
const path = require("path");
const { WebSocketServer } = require("ws");

const PORT = process.env.PORT || 3000;
const SAVE_DIR = path.join(__dirname, "saves");
if (!fs.existsSync(SAVE_DIR)) fs.mkdirSync(SAVE_DIR, { recursive: true });

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".mjs": "application/javascript; charset=utf-8",
  ".wasm": "application/wasm",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".png": "image/png",
  ".svg": "image/svg+xml",
};

function sanitizeWorldId(id) {
  return String(id || "default-oasis").replace(/[^a-zA-Z0-9_-]/g, "").slice(0, 48) || "default-oasis";
}

const server = http.createServer((req, res) => {
  const rawUrl = (req.url || "/").split("?")[0];
  const relPath = rawUrl === "/" ? "index.html" : rawUrl.replace(/^\/+/, "");
  const filePath = path.resolve(__dirname, relPath);
  if (!filePath.startsWith(path.resolve(__dirname)) || !fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
    res.writeHead(404, { "Content-Type": "text/plain" });
    res.end("Not found");
    return;
  }
  const ext = path.extname(filePath).toLowerCase();
  res.writeHead(200, {
    "Content-Type": MIME[ext] || "application/octet-stream",
    "Cache-Control": "no-cache",
  });
  fs.createReadStream(filePath).pipe(res);
});

const wss = new WebSocketServer({ server });
const clientsByName = new Map(); // displayName -> ws
const worldRooms = new Map();    // worldId -> Set<ws>

function send(ws, obj) {
  if (ws && ws.readyState === 1) ws.send(JSON.stringify(obj));
}

function broadcastRoom(worldId, obj, excludeWs = null) {
  const room = worldRooms.get(worldId);
  if (!room) return;
  const payload = JSON.stringify(obj);
  for (const peer of room) {
    if (peer !== excludeWs && peer.readyState === 1) peer.send(payload);
  }
}

wss.on("connection", (ws) => {
  let myName = null;
  let myWorld = null;

  ws.on("message", (raw) => {
    let msg;
    try { msg = JSON.parse(raw.toString()); } catch { return; }

    switch (msg.type) {
      case "register": {
        if (myName && clientsByName.get(myName) === ws) clientsByName.delete(myName);
        myName = String(msg.name || "").trim().slice(0, 24);
        if (myName) clientsByName.set(myName, ws);
        send(ws, { type: "registered", name: myName });
        break;
      }
      case "invite": {
        const targetName = String(msg.targetName || "").trim();
        const wid = sanitizeWorldId(msg.worldId || myWorld || "default-oasis");
        const target = clientsByName.get(targetName);
        if (target && target.readyState === 1) {
          send(target, { type: "invite", from: myName || "Castaway", worldId: wid });
          send(ws, { type: "invite_sent", to: targetName, worldId: wid });
        } else {
          send(ws, { type: "error", message: `Player "${targetName}" is not online.` });
        }
        break;
      }
      case "list_worlds": {
        try {
          const worlds = fs.readdirSync(SAVE_DIR)
            .filter((f) => f.endsWith(".json"))
            .map((f) => f.slice(0, -5));
          send(ws, { type: "worlds_list", worlds });
        } catch {
          send(ws, { type: "worlds_list", worlds: [] });
        }
        break;
      }
      case "join_world": {
        if (myWorld && worldRooms.has(myWorld)) {
          worldRooms.get(myWorld).delete(ws);
          if (myName) broadcastRoom(myWorld, { type: "peer_left", name: myName }, ws);
        }
        myWorld = sanitizeWorldId(msg.worldId);
        if (!worldRooms.has(myWorld)) worldRooms.set(myWorld, new Set());
        worldRooms.get(myWorld).add(ws);
        const saveFile = path.join(SAVE_DIR, `${myWorld}.json`);
        const saveData = fs.existsSync(saveFile) ? fs.readFileSync(saveFile, "utf8") : null;
        const peers = [];
        send(ws, { type: "world_joined", worldId: myWorld, saveData, peers });
        if (myName) broadcastRoom(myWorld, { type: "peer_joined", name: myName }, ws);
        break;
      }
      case "save_world": {
        const wid = sanitizeWorldId(msg.worldId || myWorld || "default-oasis");
        if (typeof msg.data === "string" && msg.data.length > 0 && msg.data.length < 2_500_000) {
          fs.writeFileSync(path.join(SAVE_DIR, `${wid}.json`), msg.data, "utf8");
          send(ws, { type: "save_ack", worldId: wid, ts: Date.now() });
        }
        break;
      }
      case "state_sync": {
        if (!myWorld || !myName) break;
        broadcastRoom(myWorld, { type: "peer_state", from: myName, state: msg.state }, ws);
        break;
      }
    }
  });

  ws.on("close", () => {
    if (myName && clientsByName.get(myName) === ws) clientsByName.delete(myName);
    if (myWorld && worldRooms.has(myWorld)) {
      worldRooms.get(myWorld).delete(ws);
      if (myName) broadcastRoom(myWorld, { type: "peer_left", name: myName }, ws);
      if (worldRooms.get(myWorld).size === 0) worldRooms.delete(myWorld);
    }
  });
});

server.listen(PORT, () => console.log(`SHIPREKD! relay running on http://localhost:${PORT}`));
