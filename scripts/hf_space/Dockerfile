# Hugging Face Spaces（Docker、CPU basic）で Gravy の対戦サーバー（python3 -m play）を動かす。
# Space は公開で、公開の Space のイメージは誰でも pull できるため、イメージには公開のもの（Rust・torch）だけを入れる。
# 非公開のコード（sakazakir/gravy）と AI の重み（非公開のモデルのリポジトリ）は、起動のたびに実行時の secret
# （GITHUB_TOKEN・HF_TOKEN）で取り、エンジン（pyenv の gravy_py）をその場でビルドする（起動に数分かかる）。
# __ で囲んだ値は scripts/hf_space/deploy.py が書き込む。
FROM python:3.12-slim
RUN apt-get update && apt-get install -y --no-install-recommends git curl ca-certificates build-essential && rm -rf /var/lib/apt/lists/*
RUN useradd -m -u 1000 user
USER user
ENV HOME=/home/user PATH=/home/user/.cargo/bin:/home/user/.local/bin:$PATH PYTHONUNBUFFERED=1
WORKDIR /home/user
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
RUN pip install --no-cache-dir --user 'numpy>=2.0' torch --index-url https://download.pytorch.org/whl/cpu --extra-index-url https://pypi.org/simple
ENV COMMIT=__COMMIT__ CKPT_REPO=__CKPT_REPO__ CKPT_FILE=__CKPT_FILE__ CKPT_LABEL="__CKPT_LABEL__"
EXPOSE 7860
# 起動: コードを取り（.git は消す）、エンジンを作り、重みを取ってから、トークンを外して対戦サーバーを動かす。
# PLAY_KEY（遊ぶ人の鍵）も実行時の secret
CMD ["sh", "-c", "set -e; cd /home/user; rm -rf app; git -c http.extraHeader=\"Authorization: Basic $(printf 'x-access-token:%s' \"$GITHUB_TOKEN\" | base64 -w0)\" clone -q https://github.com/sakazakir/gravy.git app; cd app; git checkout -q \"$COMMIT\"; rm -rf .git; CARGO_BUILD_JOBS=2 python3 pyenv/build.py; rm -rf pyenv/target; mkdir -p ckpt; curl -fsSL -H \"Authorization: Bearer $HF_TOKEN\" \"https://huggingface.co/$CKPT_REPO/resolve/main/$CKPT_FILE\" -o ckpt/ai.pt; exec env -u GITHUB_TOKEN -u HF_TOKEN python3 -m play --host 0.0.0.0 --port 7860 --ckpt ckpt/ai.pt --ckpt-label \"$CKPT_LABEL\" --results /home/user/results/results.jsonl"]
