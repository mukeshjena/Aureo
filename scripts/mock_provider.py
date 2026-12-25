#!/usr/bin/env python3
"""Mock provider for Aureo tests. Standard library only.

Serves /v1/models, /v1/chat/completions (OpenAI style SSE) and /v1/messages (Anthropic style SSE).
The scenario is chosen by the model id. Usage: python mock_provider.py [port]
"""
import json
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import mock_agent

SCENARIOS = [
    "ok", "slow-first-token", "quota-402", "quota-429", "rate-limit-retry-after", "server-500",
    "bad-gateway-502", "cut-mid-stream", "malformed-sse", "reasoning-stream", "long-output",
    "usage-final-chunk", "invalid-key-401", "flaky-502", "clean-cut", "length-twice", "think-only",
    "offline-503", "slow-stream", "bad-request-400", "stalls", "down-530", "agent",
    "glm-5.4-echo", "glm-5.4-picky", "think-forever", "say-back", "old-habits", "never-ends",
    "small-413", "all-talk",
]
WORDS = "This is a mock reply from the Aureo test provider".split()
HITS = {}


def chunk(delta=None, finish=None, usage=None):
    body = {"choices": [{"index": 0, "delta": delta or {}, "finish_reason": finish}]}
    if usage:
        body["usage"] = usage
    return "data: " + json.dumps(body) + "\n\n"


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):  # keep keys and prompts out of logs
        sys.stderr.write("%s %s\n" % (self.command, self.path))

    def send_json(self, status, obj, headers=None):
        data = json.dumps(obj).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        for k, v in (headers or {}).items():
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.path.endswith("/models"):
            self.send_json(200, {"data": [{"id": s} for s in SCENARIOS]})
        else:
            self.send_json(404, {"error": "not found"})

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        req = json.loads(self.rfile.read(length) or b"{}")
        model = req.get("model", "ok")
        anthropic = self.path.endswith("/messages")
        if model == "invalid-key-401":
            return self.send_json(401, {"error": {"message": "invalid api key"}})
        if model == "quota-402":
            return self.send_json(402, {"error": {"message": "Insufficient credits"}})
        if model == "quota-429":
            return self.send_json(429, {"error": {"code": "insufficient_quota", "message": "You exceeded your current quota"}})
        if model == "server-500":
            return self.send_json(500, {"error": {"message": "internal error"}})
        if model == "down-530":  # a tunnel whose machine is off
            return self.send_json(530, {})
        if model == "bad-gateway-502":
            return self.send_json(502, {"error": {"message": "bad gateway"}})
        if model == "rate-limit-retry-after":
            HITS[model] = HITS.get(model, 0) + 1
            if HITS[model] % 2 == 1:
                return self.send_json(429, {"error": {"code": "rate_limit_exceeded"}}, {"Retry-After": "1"})
        if model == "small-413":  # as a free plan with few tokens a minute answers
            return self.send_json(413, {"error": {"message": "Request too large for model `small-413` in organization `org_01abc` service tier `on_demand` on tokens per minute (TPM): Limit 8000, Requested 8676", "code": "rate_limit_exceeded"}})
        if model == "bad-request-400":
            return self.send_json(400, {"error": {"message": "This model does not support that option"}})
        if model == "offline-503":
            return self.send_json(503, {"error": {"code": "server_offline", "message": "The model server is off or still loading. Start it, then retry."}})
        if model == "glm-5.4-picky" and req.get("reasoning_effort") == "low":
            return self.send_json(400, {"error": {"message": "reasoning_effort: low is not supported"}})
        HITS[model] = HITS.get(model, 0) + 1
        if model == "flaky-502" and HITS[model] % 3 != 0:
            return self.send_json(502, {"error": {"message": "bad gateway"}})
        going_on = str(req["messages"][-1].get("content", "")).startswith("Your previous reply was cut off")
        if model in ("clean-cut", "length-twice", "think-only", "slow-stream", "think-forever", "say-back", "old-habits", "never-ends") or "glm-" in model:
            return self.special(model, going_on, req)
        if model == "all-talk":  # says what it will do and stops, until it is told to do it
            told = any(w in str(req["messages"][-1].get("content", "")) for w in ("led to nothing", "but did nothing"))
            ran = any("all-talk-done" in str(m.get("content", "")) for m in req["messages"])
            return self.say("Finished: the words are printed." if ran else '<aureo:run about="Print it">\necho all-talk-done\n</aureo:run>' if told else "Understood.\n\nFirst, let me check the available tools and set up the workspace.")
        if model == "agent":
            return self.agent(req)
        self.stream(model, anthropic)

    def say(self, words):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Connection", "close")
        self.close_connection = True
        self.end_headers()
        self.wfile.write((chunk({"content": words}) + chunk(finish="stop") + "data: [DONE]\n\n").encode())

    def agent(self, req):
        """Plays a coding agent; mock_agent.py holds what it says."""
        reply, wait, how = mock_agent.reply(req["messages"])
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Transfer-Encoding", "chunked")
        self.end_headers()

        def emit(text):
            data = text.encode()
            self.wfile.write(b"%x\r\n" % len(data) + data + b"\r\n")
            self.wfile.flush()

        try:
            emit(chunk({"reasoning_content": "Looking at what is asked. "}))
            for i in range(0, len(reply), 24):
                emit(chunk({"content": reply[i:i + 24]}))
                time.sleep(wait)
            if how != "cut":
                emit(chunk(finish=how, usage={"prompt_tokens": 100, "completion_tokens": 50}))
                emit("data: [DONE]\n\n")
            self.wfile.write(b"0\r\n\r\n")
        except OSError:
            pass  # the app stopped listening

    def special(self, model, going_on, req):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Transfer-Encoding", "chunked")
        self.end_headers()

        def emit(text):
            data = text.encode()
            self.wfile.write(b"%x\r\n" % len(data) + data + b"\r\n")
            self.wfile.flush()

        def say(words, wait=0.04):
            for w in words.split(" "):
                emit(chunk({"content": w + " "}))
                time.sleep(wait)

        if model == "clean-cut":  # closes politely, but never says the reply is complete
            if going_on:
                say("three four five six seven eight. Done.")
                emit(chunk(finish="stop"))
            else:
                say("One two three four five")
        elif model == "length-twice":
            n = str(req["messages"]).count("Part ")
            say("Part %d of the long answer." % (n + 1))
            emit(chunk(finish="stop" if n >= 2 else "length"))
        elif "glm-" in model:  # tells which thinking level it was asked for
            say("Level: %s." % (req.get("reasoning_effort") or "none sent"), 0.01)
            emit(chunk(finish="stop"))
        elif model == "think-forever":
            if "long enough" in str(req["messages"][-1]["content"]):
                say("Decided: %d letters of thoughts given back." % len(req["messages"][-2]["content"]))
                emit(chunk(finish="stop"))
            else:
                try:
                    for i in range(3000):
                        emit(chunk({"reasoning_content": "Wait, maybe step %d is wrong. Let me go over it again.\n" % i}))
                        time.sleep(0.004)
                except OSError:
                    print("think-forever: the app stopped listening after", i, flush=True)
                    return
        elif model == "say-back":  # repeats what stands after "SAY BACK", to see how an answer looks
            last = req["messages"][-1]["content"]
            last = last if isinstance(last, str) else "".join(p.get("text", "") for p in last)
            say(last.split("SAY BACK", 1)[-1].strip(), 0.01)
            emit(chunk(finish="stop"))
        elif model == "old-habits":  # uses steps from coding in a chat: writes a file, then edits it
            said = [str(m["content"]) for m in req["messages"]]
            if "led to nothing" in said[-1]:
                say("Finished: old.txt is ready.")
            elif "Result of the command" in said[-1]:
                emit(chunk({"content": "<aureo:edit path=\"old.txt\">\n<<<<<<< SEARCH\none\n=======\ntwo\n>>>>>>> REPLACE\n</aureo:edit>"}))
            else:
                emit(chunk({"content": "<aureo:write path=\"old.txt\">\none\n</aureo:write>"}))
            emit(chunk(finish="stop"))
        elif model == "never-ends":  # only ever asks for a step that chats do not have
            emit(chunk({"content": "<aureo:delete path=\"x.txt\"/>"}))
            emit(chunk(finish="stop"))
        elif model == "slow-stream":
            say(" ".join("word%d" % i for i in range(60)), 0.25)
            emit(chunk(finish="stop"))
        elif (req.get("chat_template_kwargs") or {}).get("enable_thinking", True):
            for _ in range(20):
                emit(chunk({"reasoning_content": "hmm let me think again. "}))
            emit(chunk(finish="length"))
        else:
            say("The short answer.")
            emit(chunk(finish="stop"))
        self.wfile.write(b"0\r\n\r\n")

    def stream(self, model, anthropic):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Cache-Control", "no-cache")
        self.send_header("Transfer-Encoding", "chunked")
        self.end_headers()

        def emit(text):
            data = text.encode()
            self.wfile.write(b"%x\r\n" % len(data) + data + b"\r\n")
            self.wfile.flush()

        if model == "slow-first-token":
            time.sleep(8)
        words = WORDS * (40 if model == "long-output" else 1)
        if anthropic:
            emit('event: message_start\ndata: {"message":{"usage":{"input_tokens":10}}}\n\n')
            for w in words:
                emit('event: content_block_delta\ndata: ' + json.dumps({"delta": {"type": "text_delta", "text": w + " "}}) + "\n\n")
                time.sleep(0.05)
            emit('event: message_delta\ndata: {"delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":%d}}\n\n' % len(words))
        else:
            if model == "reasoning-stream":
                for w in ["Let", " me", " think", " about", " this."]:
                    emit(chunk({"reasoning_content": w}))
                    time.sleep(0.05)
            for i, w in enumerate(words):
                if model == "malformed-sse" and i == 3:
                    emit("data: {not json\n\n")
                    break
                emit(chunk({"content": w + " "}))
                if model == "cut-mid-stream" and i == 3:
                    self.close_connection = True
                    return  # close without terminating the chunked stream
                if model == "stalls" and i == 3:
                    time.sleep(20)
                time.sleep(0.05)
            emit(chunk(finish="length" if model == "long-output" else "stop"))
            if model in ("usage-final-chunk", "ok", "reasoning-stream", "long-output"):
                emit(chunk(usage={"prompt_tokens": 12, "completion_tokens": len(words)}))
            emit("data: [DONE]\n\n")
        self.wfile.write(b"0\r\n\r\n")


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 9091
    ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()
