#!/usr/bin/env python3
"""Writes stdlib/ai/shaders.hsy, the compute shaders of ai.gpu compiled to SPIR-V.

The shaders are written in GLSL in stdlib/ai/shaders/; each is put after common.glsl and
compiled with glslangValidator (from the Vulkan SDK, or the glslang-tools package):
    python3 tools/gpu_shaders.py > stdlib/ai/shaders.hsy
"""
import os
import struct
import subprocess
import sys
import tempfile

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "stdlib", "ai", "shaders")
TYPES = ["F32", "F16", "BF16", "Q4_0", "Q4_1", "Q5_0", "Q5_1", "Q8_0", "Q4_K", "Q5_K", "Q6_K"]


def compile_shader(name, define=None, block=False):
    common = open(os.path.join(HERE, "common.glsl")).read()
    body = open(os.path.join(HERE, name + ".comp")).read()
    with tempfile.TemporaryDirectory() as tmp:
        src = os.path.join(tmp, "shader.comp")
        out = os.path.join(tmp, "shader.spv")
        open(src, "w").write(common + "\n" + body)
        command = ["glslangValidator", "-V", "--target-env", "vulkan1.0", "-Os", "-o", out, src]
        if define:
            command.insert(1, "-D" + define)
        if block:
            command.insert(1, "-DBLOCK")
        result = subprocess.run(command, capture_output=True, text=True)
        if result.returncode != 0:
            sys.exit(f"{name} {define or ''}: {result.stdout}{result.stderr}")
        data = open(out, "rb").read()
    return struct.unpack(f"<{len(data) // 4}I", data)


def table(name, words):
    lines = ["    " + ", ".join(f"0x{w:08X}" for w in words[i:i + 6]) for i in range(0, len(words), 6)]
    return f"comptime {name}: array[u32, {len(words)}] = [\n" + ",\n".join(lines) + "\n]\n"


print("""# ai.shaders: the compute shaders of `ai.gpu`, as SPIR-V. Written by `tools/gpu_shaders.py` from
# the GLSL of `stdlib/ai/shaders/`.
""")
for kind in TYPES:
    print(table(f"MATVEC_{kind}", compile_shader("matvec", kind)))
    print(table(f"MATVEC_{kind}_BLOCK", compile_shader("matvec", kind, block=True)))
for name in ["rmsnorm", "rope", "attention", "swiglu", "add", "store"]:
    print(table(name.upper(), compile_shader(name)))
