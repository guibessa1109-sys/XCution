#!/usr/bin/env python3
"""Espelha o projeto XCution em /storage/emulated/0/Download/XCution/.

Uso: python3 scripts/sync_backup.py

Copia todos os arquivos do projeto (exceto .git, target e builds) para
/STORAGE_ROOT, mantendo a mesma estrutura, e gera um snapshot zip em
/STORAGE_ROOT/backup/xcution-<versao>.zip.
"""
import os
import shutil
import sys
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STORAGE_ROOT = "/storage/emulated/0/Download/XCution"
SKIP_DIRS = {".git", "target", "node_modules", "__pycache__"}
SKIP_SUFFIX = (".apk", ".aab", ".gguf", ".part")


def iter_files(base):
    for cur, dirs, files in os.walk(base):
        # Mantém .github (workflow do CI) e .gitignore; só pula .git/target/etc.
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
        for f in sorted(files):
            if f.endswith(SKIP_SUFFIX):
                continue
            full = os.path.join(cur, f)
            rel = os.path.relpath(full, base)
            yield rel, full


def main():
    if not os.path.isdir("/storage/emulated/0/Download"):
        print("Download storage not available", file=sys.stderr)
        sys.exit(1)
    os.makedirs(STORAGE_ROOT, exist_ok=True)
    os.makedirs(os.path.join(STORAGE_ROOT, "backup"), exist_ok=True)

    copied = 0
    for rel, full in iter_files(ROOT):
        if rel.startswith("backup" + os.sep):
            continue
        dst = os.path.join(STORAGE_ROOT, rel)
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        shutil.copy2(full, dst)
        copied += 1

    readme = os.path.join(STORAGE_ROOT, "LEIA-ME.txt")
    with open(readme, "w", encoding="utf-8") as f:
        f.write(
            "XCution — backup espelho do projeto\n"
            "====================================\n\n"
            "Esta pasta e uma copia de /data/data/com.termux/files/home/XCution.\n"
            "Repositorio: https://github.com/guibessa1109-sys/XCution\n\n"
            "Estrutura:\n"
            "  src/          app Rust (egui/eframe)\n"
            "  catalog/      catalogo de modelos GGUF (models.json + MODELOS.md)\n"
            "  spec/         especificacao de UI e funcionalidades\n"
            "  docs/         arquitetura, roadmap, modelos, seguranca, build\n"
            "  branding/     logo SVG/PNG e paleta\n"
            "  skills/       skills (inclui skill-master, que recebera a skill do usuario)\n"
            "  plugins/      plugins locais\n"
            "  mcp/          MCP local (127.0.0.1)\n"
            "  instructions/ prompts de sistema\n"
            "  libraries/    bibliotecas de apoio\n"
            "  android/      recursos Android (icone)\n"
            "  scripts/      utilitarios (icone, backup)\n"
            "  backup/       snapshots zip\n\n"
            "APK: XCution.apk nesta pasta (ultimo build verde do CI;\n"
            "tambem em Actions > Android APK > Artifacts > XCution-apk).\n\n"
            "Para atualizar este espelho: python3 scripts/sync_backup.py\n"
        )

    zip_path = os.path.join(STORAGE_ROOT, "backup", "xcution-projeto.zip")
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as z:
        for rel, full in iter_files(ROOT):
            z.write(full, rel)
    print(f"mirrored {copied} files -> {STORAGE_ROOT}")
    print(f"snapshot -> {zip_path} ({os.path.getsize(zip_path)} bytes)")


if __name__ == "__main__":
    main()
