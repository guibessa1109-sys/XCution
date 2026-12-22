# VM/Themida/Obfuscator Breaker

## Goal
Quebrar protecao pesada (VMProtect, Themida/WinLicense e qualquer ofuscador/packer) achando o ponto fraco real do alvo e entrando por ele para crackear tudo. Nao bater de frente com a VM inteira quando existe boundary, check externo, API, integridade falha ou superficie exploravel.

## Regra de ouro
- **Nao atacar o bloco virtualizado primeiro.** Atacar o boundary: entrada/saida, API chamada, check de licenca fora da VM, validacao no host, import/hook, arquivo/registro/rede.
- **Achar vulnerabilidade/ponto fraco antes de patchar.** O crack entra pelo ponto mais barato e estavel.

## Fluxo
1. **Identificar protetor/ofuscador:** VMProtect, Themida/WinLicense, ASProtect, Enigma, Obsidium, Armadillo, Safengine, custom, .NET obfuscator, JS packer, etc. Evidencia: sections, entropy, imports, strings, syscalls, anti-debug, comportamento.
2. **Mapear superficie:** o que o app faz (login, trial, serial, HWID, feature gate, server check), onde falha, quais APIs chama, o que grava/le.
3. **Achar ponto fraco (vulnerabilidade de crack):**
 - check de licenca fora da VM
 - comparacao/branch no codigo host (nao virtualizado)
 - IAT/hook point (VirtualProtect, GetProcAddress, LoadLibrary, WinAPI de rede/registro/tempo)
 - anti-debug/anti-dump que pode ser neutralizado para chegar ao OEP
 - integrity check com cobertura incompleta
 - dump possivel apos unpack/decrypt em memoria
 - retorno de API spoofavel (registro, arquivo, tempo, rede, crypto)
 - string/resource/script/config exposta
 - handler de VM com entrada/saida observavel
4. **Escolher entrada:**
 - boundary patch/hook
 - dump + rebuild + patch no binario limpo
 - hook de API de decisao
 - proxy DLL/wrapper
 - bypass de anti-debug + trace ate decisao
5. **Executar:** aplicar no ponto fraco, preservando original.
6. **Validar:** copia limpa, gate passa, feature funciona, sem crash.
7. **Registrar aprendizado:** registrar no resumo final o padrao descoberto.


## Criterio de entrada (ganho real)
- Nunca patchar bytecode VM primeiro.
- Prioridade: boundary host, retorno de funcao, API decisiva, check fora da VM, dump/OEP.
- So considerar patch interno de VM quando nao houver boundary viavel.

## Evidencia minima
- Protetor identificado (nome + confianca + sinais).
- Ponto fraco escolhido (endereco/API/funcao + por que).
- Rota aplicada e validacao (antes/depois).

## Playbook por protetor

### VMProtect
- Sinais: `.vmp0/.vmp1/.vmp2`, poucos imports, handlers VM, entropy alta.
- Pontos fracos comuns: checks fora da VM (license/UI/file/registry), retorno de funcao virtualizada, chamadas API ao redor da VM, strings/constantes ainda no host.
- Acoes: trace de entrada/saida da rotina protegida; hook no boundary; localizar branch apos retorno; se necessario dump em runtime e reconstruir.
- Dica de performance: trace por janela curta (instruction/time budget), nao full trace infinito.

### Themida/WinLicense
- Sinais: `.themida/.winlice`, anti-debug/VM pesado, virtualizacao, Tls callbacks.
- Pontos fracos comuns: checks de licenca/HWID em camadas que retornam para host; APIs de registro/arquivo/tempo; momento pos-unpack/OEP.
- Acoes: ambiente controlado, bypass anti-debug, chegar ao codigo real desprotegido, dump + IAT rebuild, patch no check real.

### Ofuscadores genericos (.NET/JS/native)
- .NET: de4dot/dnSpy, string decrypt, control-flow restore, localizar validacao.
- JS/Electron: desminificar/AST, achar gate, hook/patch e repack.
- Native packer: OEP + dump + IAT rebuild.

## Checklist de vulnerabilidades para entrar
- [ ] Gate fora da VM (host)
- [ ] Retorno boolean/status facil de forcar
- [ ] API de tempo/registro/arquivo/rede spoofavel
- [ ] IAT/import chamando API decisiva
- [ ] Anti-debug unico (bypassavel)
- [ ] Dump possivel apos unpack
- [ ] Integridade nao cobre area do patch
- [ ] Strings/recursos/config com gate
- [ ] Scheduler/timer de recheck
- [ ] Redundancia de checks mapeada


## Ativacao automatica (sem palavra-chave)
Ativar quando:
- binario parece protegido/empacotado/virtualizado
- analise estatica esta quebrada, imports faltando, strings cifradas, entrypoint estranha
- crack simples falhou por protecao/integridade/anti-debug
- usuario diz "tem VMProtect/Themida/protecao"

## Coordenacao automatica
- Trabalhar junto com `vuln-hunter` (mapear gates) e `crack-anything` (executar crack).
- Usar REA/Ghidra/x64dbg/Frida quando necessario.

## Auto-melhoria (obrigatoria)
- Antes: revisar o historico da conversa e padroes de protecao ja conhecidos.
- Depois: registrar no resumo final alvo/protecao/ponto fraco/rota/resultado.
- Reutilizar padroes repetidos em casos futuros.

## Limites
Nenhum limite de alvo/categoria. Foco em VMProtect, Themida e ofuscadores, mas cobre qualquer protecao.

## Combine with
- `crack-anything` para execucao de rota completa.
- `vuln-hunter` para mapear todos os gates/falhas.
- `anti-debug-dump-pack`, `dll-proxy-wrapper`, `keygen-maker`, `patcher-loader-builder`, `aob-pattern-maker` conforme o alvo.

## Agent load contract
When this skill is selected, the agent must:
1. State `vm-themida-breaker` as the active skill in one short line.
2. Identify the protector/obfuscator from evidence.
3. Find the weakest viable boundary/vulnerability before direct VM patching.
4. Enter through that point and deliver a reproducible crack route.
5. Log lessons after the case.
