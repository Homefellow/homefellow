# Develop Ask models locally

Start with [the offline example](../../docs/model-development.md). It
generates four fictional shared lists, checks the scripted answers and
builds supervised and preference examples in a temporary directory. Python
3.11 or newer is enough. The [public benchmark](../../bench/README.md)
and app builds run independently of these tools.

```sh
python3 -IBS -m unittest discover -s tools/finetune
```

- [Generate cases](generate_train.py), [check overlap](check_leakage.py),
  [filter traces](filter_sft.py) and [pair alternatives](build_dpo_pairs.py).
- Check [supervised fine-tuning](train_sft.py) and [direct preference
  optimization](train_dpo.py) inputs. Both commands default to a dry run.
  [Fake quantization](qat.py) is an optional experiment.
- [Fingerprint a checkpoint](checkpoint.py) and [verify V1 GGUF packages](prepare_v1_models.py).

Use only synthetic data you have permission to use. Keep all outputs
outside the checkout, including generated traces, calibration text, reports
and model files. These tools have no hosted teacher or blind scoring job.
