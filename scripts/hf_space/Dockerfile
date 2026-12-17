# Hugging Face Spaces（Docker、CPU basic）で Gravy の対戦サーバー（python3 -m play）を動かす。
# Space は公開で、公開の Space のイメージは誰でも pull できるため、イメージには公開のもの（Rust・torch）だけを入れる。
# 非公開のコード（sakazakir/gravy の git archive。deploy.py が非公開のモデルのリポジトリに上げる）と AI の重みは、
# 起動のたびに実行時の secret HF_TOKEN で取り、エンジン（pyenv の gravy_py）をその場でビルドする（起動に数分かかる）。
# FE_FILE があれば Talishar の画面（sakazakir/iar-simu の play/talishar_fe、GPL-3.0。ビルド・LICENSE・パッチ・上流のコミット）も
# 同じように取り、対局の画面にする。__ で囲んだ値は scripts/hf_space/deploy.py が書き込む。
FROM python:3.12-slim
RUN apt-get update && apt-get install -y --no-install-recommends git curl ca-certificates build-essential && rm -rf /var/lib/apt/lists/*
RUN useradd -m -u 1000 user
USER user
ENV HOME=/home/user PATH=/home/user/.cargo/bin:/home/user/.local/bin:$PATH PYTHONUNBUFFERED=1
WORKDIR /home/user
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
RUN pip install --no-cache-dir --user 'numpy>=2.0' torch --index-url https://download.pytorch.org/whl/cpu --extra-index-url https://pypi.org/simple
ENV COMMIT=__COMMIT__ SRC_FILE=__SRC_FILE__ FE_FILE=__FE_FILE__ CKPT_REPO=__CKPT_REPO__ CKPT_FILE=__CKPT_FILE__ CKPT_LABEL="__CKPT_LABEL__" GRAVY_LOOKAHEAD=__LOOKAHEAD__ CKPT_OLD_FILE=__CKPT_OLD_FILE__ GRAVY_CKPT_OLD_LABEL="__CKPT_OLD_LABEL__" CKPT_HERO_FILE=__CKPT_HERO_FILE__ CKPT_HERO_NAME=__CKPT_HERO_NAME__ CKPT_HERO_LABEL="__CKPT_HERO_LABEL__"
EXPOSE 7860
# 起動: コードを取り、エンジンを作り、重みを取ってから、トークンを外して対戦サーバーを動かす。
# PLAY_KEY（遊ぶ人の鍵）も実行時の secret
CMD ["sh", "-c", "set -e; cd /home/user; rm -rf app; mkdir -p app; curl -fsSL -H \"Authorization: Bearer $HF_TOKEN\" \"https://huggingface.co/$CKPT_REPO/resolve/main/$SRC_FILE\" | tar -xz -C app; cd app; CARGO_BUILD_JOBS=2 python3 pyenv/build.py; rm -rf pyenv/target; mkdir -p ckpt; curl -fsSL -H \"Authorization: Bearer $HF_TOKEN\" \"https://huggingface.co/$CKPT_REPO/resolve/main/$CKPT_FILE\"  -o ckpt/ai.pt; if [ \"$CKPT_OLD_FILE\" != - ]; then curl -fsSL -H \"Authorization: Bearer $HF_TOKEN\" \"https://huggingface.co/$CKPT_REPO/resolve/main/$CKPT_OLD_FILE\" -o ckpt/old.pt; export GRAVY_CKPT_OLD=ckpt/old.pt; fi; if [ \"$CKPT_HERO_FILE\" != - ]; then curl -fsSL -H \"Authorization: Bearer $HF_TOKEN\" \"https://huggingface.co/$CKPT_REPO/resolve/main/$CKPT_HERO_FILE\" -o ckpt/hero.pt; export GRAVY_CKPT_HERO=\"$CKPT_HERO_NAME=ckpt/hero.pt\" GRAVY_CKPT_HERO_LABEL=\"$CKPT_HERO_NAME=$CKPT_HERO_LABEL\"; fi; FE=''; if [ \"$FE_FILE\" != - ]; then mkdir -p fe; if curl -fsSL -H \"Authorization: Bearer $HF_TOKEN\" \"https://huggingface.co/$CKPT_REPO/resolve/main/$FE_FILE\" | tar -xz -C fe; then FE='--fe-dist fe/dist'; else echo 'Talishar の画面を取れなかった（簡易画面で動かす）'; fi; fi; exec env -u HF_TOKEN python3 -m play $FE --host 0.0.0.0 --port 7860 --ckpt ckpt/ai.pt --ckpt-label \"$CKPT_LABEL\" --results /home/user/results/results.jsonl"]
