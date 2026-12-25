"""Check preference pairs or explicitly refine a local supervised LoRA adapter."""

import math
from pathlib import Path
import random

from qat import attach_qat
from training import encode_with_assistant_mask, local_model, parser_for, save_model, setup


def main():
    parser = parser_for(__doc__, "dpo")
    parser.add_argument("--sft-adapter", type=Path, help="Reviewed local SFT adapter directory")
    parser.add_argument("--adapter-sha256", help="Reviewed checkpoint.py digest of the SFT adapter")
    parser.add_argument("--beta", type=float, default=0.1)
    parser.add_argument("--rpo-alpha", type=float, default=0.2, help="Chosen answer NLL weight")
    args, config, train, dev = setup(parser, "dpo")
    if not args.train:
        print("DRY RUN OK")
        return

    import torch
    import torch.nn.functional as F
    from peft import PeftModel

    tokenizer, base = local_model(args)
    model = PeftModel.from_pretrained(base, str(args.sft_adapter.resolve()),
                                      is_trainable=True, local_files_only=True)
    device = next(model.parameters()).device

    def logp(turn):
        ids = torch.tensor([turn["input_ids"]], device=device)
        labels = torch.tensor(turn["labels"][1:], device=device)
        mask = labels.ne(-100)
        logits = model(input_ids=ids, use_cache=False).logits[0, :-1]
        nll = F.cross_entropy(logits[mask].float(), labels[mask], reduction="none")
        return -nll.sum(), nll.mean()

    # Freeze reference log probabilities before enabling either gradients or QAT.
    @torch.no_grad()
    def reference(rows):
        examples = []
        for row in rows:
            win, lose = (encode_with_assistant_mask(tokenizer, row[k], args.max_seq_len)
                         for k in ("chosen", "rejected"))
            if win and lose:
                margin = logp(win)[0] - logp(lose)[0]
                examples.append((win, lose, margin.item()))
        if not examples:
            raise ValueError("no usable pairs after tokenization")
        return examples

    model.eval()
    train_pairs, dev_pairs = reference(train), reference(dev)
    controller = attach_qat(model, config)
    params = [p for p in model.parameters() if p.requires_grad]
    optimizer = torch.optim.AdamW(params, lr=args.lr, betas=(0.9, 0.999), weight_decay=0.01)
    total = math.ceil(len(train_pairs) / args.grad_accum) * args.epochs
    rng = random.Random(args.seed)

    def loss(chosen, rejected, ref_margin):
        winner, nll = logp(chosen)
        loser, _ = logp(rejected)
        return -F.logsigmoid(args.beta * (winner - loser - ref_margin)) + args.rpo_alpha * nll

    step, losses = 0, []
    for _ in range(args.epochs):
        model.train()
        rng.shuffle(train_pairs)
        for start in range(0, len(train_pairs), args.grad_accum):
            controller.set_progress(step / max(1, total - 1))
            optimizer.zero_grad(set_to_none=True)
            batch = train_pairs[start:start + args.grad_accum]
            for sample in batch:
                (loss(*sample) / len(batch)).backward()
            torch.nn.utils.clip_grad_norm_(params, 1.0)
            optimizer.step()
            step += 1
        model.eval()
        controller.set_enabled(config.enabled)
        with torch.no_grad():
            losses.append(sum(loss(*sample).item() for sample in dev_pairs) / len(dev_pairs))
        print(f"Epoch {len(losses)} dev loss {losses[-1]:.4f}")

    stats = controller.stats()
    controller.detach()
    save_model(args, model, tokenizer, {
        "manifest_sha256": args.manifest_sha256, "qat": stats, "dev_loss": losses,
        "train_pairs": len(train_pairs), "dev_pairs": len(dev_pairs), "steps": step,
    })


if __name__ == "__main__":
    main()
