"""Check supervised examples or explicitly fit a local LoRA adapter."""

from qat import attach_qat, make_hf_trainer_callback
from training import encode_with_assistant_mask, local_model, parser_for, save_model, setup


def write_imatrix_calib(rows, out_path, max_rows=250):
    """Keep development items out of the optional quantization calibration corpus."""
    from filter_sft import encode

    step = max(1, len(rows) // max_rows)
    with out_path.open("xb") as output:
        for row in rows[::step][:max_rows]:
            for message in row["messages"]:
                output.write(encode(message))
            output.write(b"\n")


def main():
    parser = parser_for(__doc__, "sft")
    parser.add_argument("--lora-r", type=int, default=32)
    parser.add_argument("--lora-alpha", type=int, default=64)
    args, config, train, dev = setup(parser, "sft")
    write_imatrix_calib(train, args.out_dir / "imatrix_calib.txt")
    if not args.train:
        print("DRY RUN OK")
        return

    from peft import LoraConfig, get_peft_model
    from transformers import DataCollatorForSeq2Seq, Trainer, TrainingArguments

    tokenizer, base = local_model(args)

    def tokenize(rows):
        dataset = [item for row in rows
                   if (item := encode_with_assistant_mask(tokenizer, row, args.max_seq_len))]
        if not dataset:
            raise ValueError("no usable rows after tokenization")
        return dataset

    train_ds, dev_ds = tokenize(train), tokenize(dev)
    model = get_peft_model(base, LoraConfig(
        r=args.lora_r, lora_alpha=args.lora_alpha, lora_dropout=0.05,
        bias="none", task_type="CAUSAL_LM", target_modules="all-linear",
        exclude_modules=r".*(vision|visual|audio|multi_modal).*",
    ))
    controller = attach_qat(model, config)
    trainer = Trainer(
        model=model,
        args=TrainingArguments(
            output_dir=str(args.out_dir / "checkpoints"), num_train_epochs=args.epochs,
            per_device_train_batch_size=1, per_device_eval_batch_size=1,
            gradient_accumulation_steps=args.grad_accum, learning_rate=args.lr,
            lr_scheduler_type="cosine", warmup_ratio=0.05, weight_decay=0.01,
            bf16=True, gradient_checkpointing=True, gradient_checkpointing_kwargs={"use_reentrant": False},
            eval_strategy="epoch", save_strategy="epoch", save_total_limit=2,
            report_to="none", push_to_hub=False, seed=args.seed,
        ),
        train_dataset=train_ds, eval_dataset=dev_ds,
        data_collator=DataCollatorForSeq2Seq(tokenizer=tokenizer, label_pad_token_id=-100),
        callbacks=[make_hf_trainer_callback(controller)] if config.enabled else [],
    )
    trainer.train()
    stats = controller.stats()
    controller.detach()
    save_model(args, model, tokenizer, {
        "manifest_sha256": args.manifest_sha256, "qat": stats,
        "train_examples": len(train_ds), "dev_examples": len(dev_ds),
    })


if __name__ == "__main__":
    main()
