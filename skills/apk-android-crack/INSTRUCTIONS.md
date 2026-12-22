# APK Android - Crack Mod Repack

## Fluxo
1. Identificar alvo: pacote, versao, arquitetura, split APK/AAB.
2. Extrair: `apktool d app.apk -o out` (recursos/smali) e `jadx` (leitura).
3. Mapear gate: login/licenca/assinatura/premium/ads/update/root check.
4. Confirmar em runtime: `frida -U -f <pkg> -l hook.js` (hook metodo/retorno).
5. Patch: smali (retorno true/false, pular check), ou hook permanente.
6. Rebuild/assinar: `apktool b`, `zipalign`, `apksigner`/`uber-apk-signer`.
7. Validar em device limpo/emulador.

## Pontos comuns
- `SharedPreferences`, `LicenseChecker`, `Signature.check`, `PackageManager`, `root/debug/emulator`.
- SSL pinning (`OkHttp/TrustManager`).
- Compras/assinatura local.

## Artefatos
- APK original + hash, patch/smali alterado, script Frida, APK final assinado, passos.

## Criterio de pronto
- App instala, abre, gate removido, funcao alvo funciona, sem crash no fluxo principal.


## Ativacao automatica (sem palavra-chave)
Ativar por intencao do usuario, mesmo sem mencionar o nome da skill.

## Limites
Nenhum limite de alvo/categoria dentro do pedido.
