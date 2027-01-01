# Ollama API curl examples

These raw HTTP examples complement the Rust SDK documentation; they are not a crate coverage
matrix or a substitute for the [official Ollama API documentation](https://docs.ollama.com/api/introduction).
Model availability, capabilities, resource requirements, and server behavior vary by environment
and Ollama version. Verify model-specific guidance before using these examples in production.

> [!WARNING]
> A default local Ollama API has no HTTP authentication. These examples keep the server and Docker
> port bound to loopback. Never bind an unauthenticated server to a public or untrusted network;
> use an authenticated HTTPS proxy when remote access is required.

## Base Configuration

- **Default Base URL**: `http://localhost:11434`
- **Model**: `qwen3:30b-a3b`
- **Embedding Model**: `qwen3-embedding:8b`
- **Authentication**: none for the loopback-only local setup below

The examples use the default models of `ollama-cli`. Replace them with models that your server has.

## Environment Variables

Set these for the server process, before `ollama serve`:

```bash
export OLLAMA_HOST="127.0.0.1:11434" # Keep the API on loopback
export OLLAMA_MODELS="/usr/share/ollama/.ollama/models" # Model storage path
export OLLAMA_KEEP_ALIVE="5m"        # How long an idle model stays loaded
export OLLAMA_CONTEXT_LENGTH="8192"  # Default context window in tokens
export OLLAMA_NUM_PARALLEL="4"       # Parallel requests per model
export OLLAMA_MAX_LOADED_MODELS="1"  # Models in memory at the same time
```

## Docker Setup

```bash
docker run -d \
  --gpus=all \
  -v ollama:/root/.ollama \
  -p 127.0.0.1:11434:11434 \
  --name ollama \
  ollama/ollama

docker exec -it ollama ollama pull qwen3:30b-a3b
docker exec -it ollama ollama pull qwen3-embedding:8b
```

Leave out `--gpus=all` on a machine without an NVIDIA GPU.

## Model Setup Commands

For a server that runs on the host instead of in the container:

```bash
ollama pull qwen3:30b-a3b
ollama pull qwen3-embedding:8b
```

---

## 1. Core Generation APIs

### Generate Completion (Streaming)

```bash
curl http://localhost:11434/api/generate \
  -d '{
    "model": "qwen3:30b-a3b",
    "prompt": "Why is the sky blue?",
    "stream": true
  }'
```

### Generate Completion (Non-Streaming)

```bash
curl http://localhost:11434/api/generate \
  -d '{
    "model": "qwen3:30b-a3b",
    "prompt": "Why is the sky blue?",
    "stream": false
  }'
```

### Generate with Options

```bash
curl http://localhost:11434/api/generate \
  -d '{
    "model": "qwen3:30b-a3b",
    "prompt": "Tell me a story",
    "stream": false,
    "options": {
      "temperature": 0.7,
      "top_p": 0.9,
      "top_k": 40,
      "num_predict": 200,
      "num_ctx": 8192,
      "stop": ["\n", "END"],
      "seed": 42
    }
  }'
```

### Generate with System Prompt

```bash
curl http://localhost:11434/api/generate \
  -d '{
    "model": "qwen3:30b-a3b",
    "prompt": "Hello",
    "system": "You are a helpful AI assistant that speaks like a pirate.",
    "stream": false
  }'
```

### Generate with Context (Conversation Memory)

`context` holds the tokens that an earlier reply returned. The server deprecates it; use the chat API
for new code.

```bash
curl http://localhost:11434/api/generate \
  -d '{
    "model": "qwen3:30b-a3b",
    "prompt": "What did I just ask?",
    "context": [1, 2, 3, 4, 5],
    "stream": false
  }'
```

### Generate with Custom Template

```bash
curl http://localhost:11434/api/generate \
  -d '{
    "model": "qwen3:30b-a3b",
    "prompt": "Hello",
    "template": "{{ .System }}\nUSER: {{ .Prompt }}\nASSISTANT:",
    "stream": false
  }'
```

### Generate with Keep Alive

An empty or missing `prompt` only loads the model, and `0` unloads it.

```bash
curl http://localhost:11434/api/generate \
  -d '{
    "model": "qwen3:30b-a3b",
    "prompt": "Quick question: what is 2+2?",
    "keep_alive": "10m",
    "stream": false
  }'
```

### Generate with JSON Format

```bash
curl http://localhost:11434/api/generate \
  -d '{
    "model": "qwen3:30b-a3b",
    "prompt": "List 3 colors in JSON format",
    "format": "json",
    "stream": false
  }'
```

### Generate Raw (No Formatting)

```bash
curl http://localhost:11434/api/generate \
  -d '{
    "model": "qwen3:30b-a3b",
    "prompt": "<|im_start|>user\nHello<|im_end|>\n<|im_start|>assistant",
    "raw": true,
    "stream": false
  }'
```

---

## 2. Chat APIs

### Chat Completion (Streaming)

```bash
curl http://localhost:11434/api/chat \
  -d '{
    "model": "qwen3:30b-a3b",
    "messages": [
      {
        "role": "user",
        "content": "Hello! How are you?"
      }
    ],
    "stream": true
  }'
```

### Chat Completion (Non-Streaming)

```bash
curl http://localhost:11434/api/chat \
  -d '{
    "model": "qwen3:30b-a3b",
    "messages": [
      {
        "role": "user",
        "content": "Hello! How are you?"
      }
    ],
    "stream": false
  }'
```

### Multi-Turn Conversation

```bash
curl http://localhost:11434/api/chat \
  -d '{
    "model": "qwen3:30b-a3b",
    "messages": [
      {
        "role": "system",
        "content": "You are a helpful math tutor."
      },
      {
        "role": "user",
        "content": "What is calculus?"
      },
      {
        "role": "assistant",
        "content": "Calculus is a branch of mathematics that studies continuous change."
      },
      {
        "role": "user",
        "content": "Can you give me an example?"
      }
    ],
    "stream": false
  }'
```

### Chat with Options

```bash
curl http://localhost:11434/api/chat \
  -d '{
    "model": "qwen3:30b-a3b",
    "messages": [
      {
        "role": "user",
        "content": "Write a creative story"
      }
    ],
    "options": {
      "temperature": 0.9,
      "top_p": 0.95,
      "num_predict": 500,
      "num_ctx": 8192
    },
    "stream": false
  }'
```

### Chat with Tools/Functions

```bash
curl http://localhost:11434/api/chat \
  -d '{
    "model": "qwen3:30b-a3b",
    "messages": [
      {
        "role": "user",
        "content": "What is the weather in San Francisco?"
      }
    ],
    "tools": [
      {
        "type": "function",
        "function": {
          "name": "get_weather",
          "description": "Get the weather for a location",
          "parameters": {
            "type": "object",
            "properties": {
              "location": {
                "type": "string",
                "description": "The city and state"
              }
            },
            "required": ["location"]
          }
        }
      }
    ],
    "stream": false
  }'
```

---

## 3. Embedding APIs

### Generate Embeddings

```bash
curl http://localhost:11434/api/embed \
  -d '{
    "model": "qwen3-embedding:8b",
    "input": "The sky is blue because of Rayleigh scattering"
  }'
```

### Generate Batch Embeddings

```bash
curl http://localhost:11434/api/embed \
  -d '{
    "model": "qwen3-embedding:8b",
    "input": [
      "The sky is blue",
      "Grass is green",
      "Roses are red"
    ]
  }'
```

### Generate Embeddings with Options

```bash
curl http://localhost:11434/api/embed \
  -d '{
    "model": "qwen3-embedding:8b",
    "input": "Machine learning is fascinating",
    "truncate": true,
    "options": {
      "temperature": 0.1
    },
    "keep_alive": "5m"
  }'
```

### Generate Embeddings (Deprecated API)

```bash
curl http://localhost:11434/api/embeddings \
  -d '{
    "model": "qwen3-embedding:8b",
    "prompt": "The quick brown fox"
  }'
```

---

## 4. Model Management APIs

### Pull Models

```bash
curl http://localhost:11434/api/pull \
  -d '{
    "model": "qwen3:30b-a3b",
    "stream": true
  }'

curl http://localhost:11434/api/pull \
  -d '{
    "model": "qwen3-embedding:8b",
    "stream": true
  }'
```

### Pull Model (Non-Streaming)

```bash
curl http://localhost:11434/api/pull \
  -d '{
    "model": "qwen3:30b-a3b",
    "stream": false
  }'
```

### Create a Custom Model

```bash
curl http://localhost:11434/api/create \
  -d '{
    "model": "qwen3-custom",
    "from": "qwen3:30b-a3b",
    "system": "You are a specialized AI assistant for coding tasks.",
    "parameters": {"temperature": 0.7, "num_ctx": 8192},
    "stream": true
  }'
```

The server quantizes only safetensors imports. Quantize a GGUF model before importing it.

### Copy a Model

```bash
curl http://localhost:11434/api/copy \
  -d '{
    "source": "qwen3:30b-a3b",
    "destination": "my-qwen3"
  }'
```

### Delete a Model

```bash
curl -X DELETE http://localhost:11434/api/delete \
  -d '{
    "model": "qwen3:old"
  }'
```

### Show Model Information

```bash
curl http://localhost:11434/api/show \
  -d '{
    "model": "qwen3:30b-a3b"
  }'
```

### Show Model with Verbose Details

```bash
curl http://localhost:11434/api/show \
  -d '{
    "model": "qwen3:30b-a3b",
    "verbose": true
  }'
```

---

## 5. Model Listing APIs

### List All Models

```bash
curl http://localhost:11434/api/tags
```

### List Running Models

```bash
curl http://localhost:11434/api/ps
```

---

## 6. Blob Management APIs

### Check if Blob Exists

```bash
curl -I http://localhost:11434/api/blobs/sha256:29fdb92e57cf0827ded04ae6461b5931d01fa595843f55d36f5b275a52087dd2
```

### Create a Blob

The digest in the URL is the SHA-256 of the file, as `sha256sum model.gguf` prints it.

```bash
curl -T model.gguf -X POST \
  http://localhost:11434/api/blobs/sha256:29fdb92e57cf0827ded04ae6461b5931d01fa595843f55d36f5b275a52087dd2
```

---

## 7. OpenAI Compatibility API

### Chat Completions (OpenAI Format)

```bash
curl http://localhost:11434/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer ollama" \
  -d '{
    "model": "qwen3:30b-a3b",
    "messages": [
      {
        "role": "system",
        "content": "You are a helpful assistant."
      },
      {
        "role": "user",
        "content": "Hello!"
      }
    ]
  }'
```

### Streaming Chat Completions

```bash
curl http://localhost:11434/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer ollama" \
  -d '{
    "model": "qwen3:30b-a3b",
    "messages": [
      {
        "role": "user",
        "content": "Tell me a story"
      }
    ],
    "stream": true
  }'
```

### Chat with Tools (OpenAI Format)

```bash
curl http://localhost:11434/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer ollama" \
  -d '{
    "model": "qwen3:30b-a3b",
    "messages": [
      {
        "role": "user",
        "content": "What is the weather in Paris?"
      }
    ],
    "tools": [
      {
        "type": "function",
        "function": {
          "name": "get_weather",
          "description": "Get weather for a city",
          "parameters": {
            "type": "object",
            "properties": {
              "city": {"type": "string"}
            },
            "required": ["city"]
          }
        }
      }
    ]
  }'
```

### Embeddings (OpenAI Format)

```bash
curl http://localhost:11434/v1/embeddings \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer ollama" \
  -d '{
    "model": "qwen3-embedding:8b",
    "input": "The quick brown fox jumps over the lazy dog"
  }'
```

### List Models (OpenAI Format)

```bash
curl http://localhost:11434/v1/models \
  -H "Authorization: Bearer ollama"
```

### Legacy Completions (OpenAI Format)

```bash
curl http://localhost:11434/v1/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer ollama" \
  -d '{
    "model": "qwen3:30b-a3b",
    "prompt": "Once upon a time",
    "max_tokens": 100,
    "temperature": 0.7
  }'
```

---

## 8. Options and Server Status

### Runtime Options

These are the options that Ollama 0.40 defines, besides `draft_num_predict` and the deprecated
`typical_p`. All are optional.

```bash
curl http://localhost:11434/api/generate \
  -d '{
    "model": "qwen3:30b-a3b",
    "prompt": "Explain quantum computing",
    "options": {
      "num_ctx": 8192,
      "num_batch": 512,
      "num_gpu": 99,
      "main_gpu": 0,
      "use_mmap": true,
      "num_thread": 16,
      "num_keep": 24,
      "seed": 42,
      "num_predict": 256,
      "top_k": 40,
      "top_p": 0.9,
      "min_p": 0.0,
      "repeat_last_n": 64,
      "temperature": 0.8,
      "repeat_penalty": 1.1,
      "presence_penalty": 0.0,
      "frequency_penalty": 0.0,
      "stop": ["\n", "User:"]
    },
    "stream": false
  }'
```

### Health Check

```bash
# Check if Ollama is running
curl http://localhost:11434/
# Returns: "Ollama is running"
```

### Version Check

```bash
curl http://localhost:11434/api/version
```
