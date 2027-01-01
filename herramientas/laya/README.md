# Enseñar a Laya

Laya es el modelo pequeño que decide lo sencillo en la gráfica mientras se habla. Aquí están las frases con las que se le enseñó y los programas que la dejan en `laya.onnx` y `laya.bin`, lo que lee [`src/laya.rs`](../../src/laya.rs). Cómo encaja en la conversación, en [docs/VOZ.md](../../docs/VOZ.md).

Los pesos no van en el repositorio (cientos de MB): la barra los descarga de la release `laya-1`. El modelo de partida es [`convaiinnovations/laya-multilingual`](https://huggingface.co/convaiinnovations/laya-multilingual), con licencia Apache 2.0.

## Qué hace falta

- Una gráfica NVIDIA. Se hizo en una RTX 3080 Ti con Python 3.12, `torch 2.14.1+cu126`, `transformers 5.27.1`, `numpy 2.6.0`, `tokenizers 0.23.3` y `safetensors 0.8.0`.
- En esta carpeta, sin subirlo: `modelo/` (el de Hugging Face: `config.json`, `encoder/`, `tokenizer/`, `model.safetensors`, `rl_agent_config.json`) y `rueda/laya/` (el paquete `laya 0.7.1` de PyPI, descomprimido).
- Son unos 3 GB contando torch. Pide permiso a la persona antes de bajarlo. Si `pip` se queda parado, suele ser por IPv6; `python baja.py <carpeta> torch laya==0.7.1` baja las ruedas con curl y comprueba su suma.

## Los pasos

Se ejecutan desde esta carpeta. El 31 de diciembre de 2026 se repitieron desde cero, solo con lo que hay aquí y el modelo de partida, en la misma gráfica: `ensena2.py` y `ensena4.py` tardaron unos 3 minutos y medio cada uno, `exporta4.py` menos de uno, y salieron los mismos archivos byte a byte. En otra gráfica pueden variar un poco.

| Orden | Qué hace |
|---|---|
| `python gen.py` y `python gen2.py` | Escriben las frases de `gen/` con Haiku, a través de Claude Code. Ya están hechas: solo hacen lo que falte |
| `python ensena2.py` | Primera vuelta, con unas 2.900 frases. Deja `ensenada2.pt` |
| `python ensena4.py` | Segunda vuelta: frases cortas y frases trampa. Deja `ensenada4.pt` |
| `python compara.py ensenada4.pt` | Aciertos y fallos en frases cortas, sin orden, examen y práctica |
| `python cortas.py` | Lo mismo, frase a frase, con las de menos de cinco palabras |
| `python exporta4.py` | Deja en `sale4/` `laya.onnx`, `laya.bin` y `prueba.json` |

Para usarla, copia `laya.onnx` y `laya.bin` a `%USERPROFILE%\Rustydows\laya`. Para ver que la barra contesta lo mismo que Python, con los tres archivos en una carpeta:

```powershell
$env:RUSTY_LAYA = '<carpeta>'; cargo test de_verdad -- --ignored --nocapture
```

## Los datos

- `gen/<clase>.txt`: una frase por línea. El signo `|` va justo donde la orden ya se entiende; lo de detrás es el motivo. `nada0` a `nada4` son frases en las que no hay que hacer nada.
- `cortas_datos.py` y `contraste.py`: frases cortas y parejas que se parecen a una orden sin serlo.
- `examen.txt`: 79 frases que nunca se usan para enseñar. No las metas en `gen/`.
- `ordenes.py`: las 20 clases. Su orden tiene que ser el mismo que `CLASES` en `src/laya.rs`.
- `filas.json`: quince frases con sus tiempos en 69 grabaciones de Claude; sale en el informe de [docs/VOZ.md](../../docs/VOZ.md#laya).

## Las sumas de la que está en uso

| Archivo | SHA-256 |
|---|---|
| `ensenada4.pt` | `3e42f0b10560ee0711b0db43fe504f8fccc13728905892a3cc412180201ecc23` |
| `laya.onnx` | `ab27317986d7efe8f36aaafca49910984f86427529a04166de37801525104f6c` |
| `laya.bin` | `3e2702cc86f1981f630d79a1e93474b095cbd3933a402767979871dfae903fe2` |

## Lo aprendido

- Sin enseñarle acierta la mitad y se equivoca muy segura: «más bajo» lo leía como subir, con un 93 %.
- El primer examen no tenía frases de menos de cinco palabras y ahí se callaba (6 de 39). Mide siempre también cortas y trampas.
- Lo que más ayudaría ahora son frases reales de quien la usa.
