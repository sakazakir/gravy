# Hugging Face Spaces（Docker、CPU basic）で Gravy の対戦サーバー（python3 -m play）を動かす。
# Space の中身はこのファイルと README.md だけ。コードは非公開の GitHub（sakazakir/gravy）から、AI の重みは非公開の
# モデルのリポジトリから、ビルドのときに Space の secret（GITHUB_TOKEN・HF_TOKEN）で取る。
# __ で囲んだ値は scripts/hf_space/deploy.py が書き込む。Rust のエンジン（pyenv の gravy_py）はビルドのときに作る。
FROM python:3.12-slim
RUN apt-get update && apt-get install -y --no-install-recommends git curl ca-certificates build-essential && rm -rf /var/lib/apt/lists/*
RUN useradd -m -u 1000 user
USER user
ENV HOME=/home/user PATH=/home/user/.cargo/bin:/home/user/.local/bin:$PATH PYTHONUNBUFFERED=1
WORKDIR /home/user
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
RUN pip install --no-cache-dir --user 'numpy>=2.0' torch --index-url https://download.pytorch.org/whl/cpu --extra-index-url https://pypi.org/simple
ENV COMMIT=__COMMIT__ CKPT_REPO=__CKPT_REPO__ CKPT_FILE=__CKPT_FILE__ CKPT_LABEL="__CKPT_LABEL__"
RUN --mount=type=secret,id=GITHUB_TOKEN,mode=0444,required=true \
    git -c http.extraHeader="Authorization: Basic $(printf 'x-access-token:%s' "$(cat /run/secrets/GITHUB_TOKEN)" | base64 -w0)" \
    clone -q "https://github.com/sakazakir/gravy.git" app && git -C app checkout -q "$COMMIT" && git -C app remote remove origin
RUN cd app && CARGO_BUILD_JOBS=2 python3 pyenv/build.py && rm -rf pyenv/target engine/target ~/.cargo/registry
RUN --mount=type=secret,id=HF_TOKEN,mode=0444,required=true \
    mkdir -p app/ckpt && curl -fsSL -H "Authorization: Bearer $(cat /run/secrets/HF_TOKEN)" \
    "https://huggingface.co/$CKPT_REPO/resolve/main/$CKPT_FILE" -o app/ckpt/ai.pt
WORKDIR /home/user/app
EXPOSE 7860
# PLAY_KEY（遊ぶ人の鍵）は実行時の secret。ビルドにだけ使うトークンは対戦サーバーのプロセスに渡さない
CMD ["sh", "-c", "exec env -u GITHUB_TOKEN -u HF_TOKEN python3 -m play --host 0.0.0.0 --port 7860 --ckpt ckpt/ai.pt --ckpt-label \"$CKPT_LABEL\" --results /home/user/results/results.jsonl"]
