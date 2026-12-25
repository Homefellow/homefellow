"""Experimental per-group fake quantization for plain linear and merged LoRA weights.

The straight-through estimator passes gradients through simulated rounding.
This approximation does not implement a specific GGUF encoder or predict its scores.
Detach the controller before merging and exporting a model.
"""

from __future__ import annotations

import argparse
from dataclasses import asdict, dataclass
from typing import Any


DEFAULT_EXCLUDE_PATTERNS: tuple[str, ...] = (
    "lm_head",
    "embed_tokens",
    "wte",
    "wpe",
    "vision",
    "visual",
    "audio",
    "multi_modal",
    "mm_projector",
)


@dataclass
class QATConfig:
    enabled: bool = False
    bits: int = 4
    group_size: int = 32
    scheme: str = "asym"  # "asym" or "sym"
    start_ratio: float = 0.5
    ramp_ratio: float = 0.05
    cache_step: bool = False
    exclude_patterns: tuple[str, ...] = DEFAULT_EXCLUDE_PATTERNS

    def validate(self) -> None:
        if self.bits < 2 or self.bits > 8:
            raise ValueError(f"qat bits must be in [2, 8], got {self.bits}")
        if self.group_size < 0:
            raise ValueError(f"qat group_size must be >= 0, got {self.group_size}")
        if self.scheme not in ("asym", "sym"):
            raise ValueError(f"qat scheme must be 'asym' or 'sym', got {self.scheme!r}")
        if not (0.0 <= self.start_ratio <= 1.0):
            raise ValueError(f"qat start_ratio must be in [0, 1], got {self.start_ratio}")
        if not (0.0 <= self.ramp_ratio <= 1.0):
            raise ValueError(f"qat ramp_ratio must be in [0, 1], got {self.ramp_ratio}")

    def compute_blend(self, progress: float) -> float:
        """Return QAT blend factor in [0.0, 1.0] for normalized training progress in [0.0, 1.0]."""
        if not self.enabled:
            return 0.0
        p = max(0.0, min(1.0, float(progress)))
        if p < self.start_ratio:
            return 0.0
        if self.ramp_ratio <= 1e-9:
            return 1.0
        return min(1.0, (p - self.start_ratio) / self.ramp_ratio)

    def to_manifest(self) -> dict[str, Any]:
        d = asdict(self)
        d["exclude_patterns"] = list(self.exclude_patterns)
        return d


def add_qat_args(ap: argparse.ArgumentParser, default_start_ratio: float = 0.5, default_ramp_ratio: float = 0.05) -> None:
    """Register consistent QAT CLI arguments on a trainer ArgumentParser."""
    grp = ap.add_argument_group("Quantization-Aware Training (QAT)")
    grp.add_argument(
        "--qat",
        action="store_true",
        help="Enable pure-PyTorch fake-quantization QAT for linear weights",
    )
    grp.add_argument(
        "--qat-bits",
        type=int,
        default=4,
        help="Fake-quantization bit width (default: 4)",
    )
    grp.add_argument(
        "--qat-group-size",
        type=int,
        default=32,
        help="Quantization group size along in_features (default: 32, use 0 for per-row)",
    )
    grp.add_argument(
        "--qat-scheme",
        choices=("asym", "sym"),
        default="asym",
        help="Quantization grid: asym (min+scale) or sym (centered)",
    )
    grp.add_argument(
        "--qat-start-ratio",
        type=float,
        default=default_start_ratio,
        help=f"Training progress fraction [0..1] when QAT activates (default: {default_start_ratio})",
    )
    grp.add_argument(
        "--qat-ramp-ratio",
        type=float,
        default=default_ramp_ratio,
        help=f"Linear blend-in fraction [0..1] after --qat-start-ratio (default: {default_ramp_ratio}; 0=hard switch)",
    )
    grp.add_argument(
        "--qat-cache-step",
        action="store_true",
        help="Cache fake-quantized layer weights across grad-accum micro-batches (auto-invalidated via tensor._version on optimizer.step(); faster on high-VRAM hosts)",
    )


def qat_config_from_args(args: argparse.Namespace) -> QATConfig:
    cfg = QATConfig(
        enabled=bool(getattr(args, "qat", False)),
        bits=int(getattr(args, "qat_bits", 4)),
        group_size=int(getattr(args, "qat_group_size", 32)),
        scheme=str(getattr(args, "qat_scheme", "asym")),
        start_ratio=float(getattr(args, "qat_start_ratio", 0.5)),
        ramp_ratio=float(getattr(args, "qat_ramp_ratio", 0.05)),
        cache_step=bool(getattr(args, "qat_cache_step", False)),
    )
    cfg.validate()
    return cfg


def fake_quantize_weight_tensor(
    weight: Any,
    bits: int = 4,
    group_size: int = 32,
    scheme: str = "asym",
    blend: float = 1.0,
) -> Any:
    """Fake-quantize a 2D weight tensor `(out_features, in_features)` without autograd tracking.

    When `blend < 1.0`, linearly interpolates between original weight and fake-quantized
    weight: `(1 - blend) * w + blend * Q(w)`.
    """
    import torch
    import torch.nn.functional as F

    if blend <= 0.0:
        return weight

    orig_dtype = weight.dtype
    w = weight.detach().float()
    if w.ndim != 2:
        raise ValueError(f"fake_quantize_weight_tensor expects 2D weight, got shape {tuple(w.shape)}")

    out_features, in_features = w.shape
    gs = in_features if (group_size <= 0 or group_size >= in_features) else group_size
    pad = (gs - (in_features % gs)) % gs
    if pad:
        w_padded = F.pad(w, (0, pad))
    else:
        w_padded = w

    g = w_padded.view(out_features, -1, gs)

    if scheme == "asym":
        qmax = float((1 << bits) - 1)
        w_min = g.amin(dim=-1, keepdim=True)
        w_max = g.amax(dim=-1, keepdim=True)
        scale = (w_max - w_min).clamp(min=1e-8) / qmax
        q = torch.round((g - w_min) / scale).clamp(0.0, qmax)
        deq = q * scale + w_min
    elif scheme == "sym":
        qmin = float(-(1 << (bits - 1)))
        qmax = float((1 << (bits - 1)) - 1)
        amax = g.abs().amax(dim=-1, keepdim=True).clamp(min=1e-8)
        scale = amax / qmax
        q = torch.round(g / scale).clamp(qmin, qmax)
        deq = q * scale
    else:
        raise ValueError(f"unknown qat scheme: {scheme!r}")

    deq = deq.view(out_features, in_features + pad)
    if pad:
        deq = deq[:, :in_features]

    if blend < 1.0:
        deq = (1.0 - blend) * w + blend * deq

    return deq.to(orig_dtype)


def fake_quantize_ste(
    weight: Any,
    bits: int = 4,
    group_size: int = 32,
    scheme: str = "asym",
    blend: float = 1.0,
) -> Any:
    """Apply fake quantization with Straight-Through Estimator (`dQ(w)/dw = I`)."""
    if blend <= 0.0:
        return weight
    q = fake_quantize_weight_tensor(weight, bits=bits, group_size=group_size, scheme=scheme, blend=blend)
    return weight + (q - weight.detach())


def _build_autograd_fns():
    import torch
    import torch.nn.functional as F

    class _QATFullLinearFn(torch.autograd.Function):
        @staticmethod
        def forward(ctx, x, weight, bias, bits: int, group_size: int, scheme: str, blend: float, cache_box):
            with torch.no_grad():
                w_q = None
                key = (weight._version, round(blend, 6), x.dtype) if cache_box is not None else None
                if cache_box is not None and cache_box.get("key") == key:
                    w_q = cache_box["w"]
                if w_q is None:
                    w_q = fake_quantize_weight_tensor(
                        weight, bits=bits, group_size=group_size, scheme=scheme, blend=blend
                    ).to(x.dtype)
                    if cache_box is not None:
                        cache_box["key"] = key
                        cache_box["w"] = w_q
            out = F.linear(x, w_q, bias.to(x.dtype) if bias is not None else None)
            ctx.save_for_backward(x, weight, bias)
            ctx.qat_params = (bits, group_size, scheme, blend, cache_box)
            return out

        @staticmethod
        def backward(ctx, grad_out):
            x, weight, bias = ctx.saved_tensors
            bits, group_size, scheme, blend, cache_box = ctx.qat_params
            grad_x = grad_w = grad_b = None

            grad_2d = grad_out.reshape(-1, grad_out.shape[-1])
            x_2d = x.reshape(-1, x.shape[-1])

            if ctx.needs_input_grad[0]:
                with torch.no_grad():
                    w_q = None
                    key = (weight._version, round(blend, 6), grad_2d.dtype) if cache_box is not None else None
                    if cache_box is not None and cache_box.get("key") == key:
                        w_q = cache_box["w"]
                    if w_q is None:
                        w_q = fake_quantize_weight_tensor(
                            weight, bits=bits, group_size=group_size, scheme=scheme, blend=blend
                        ).to(grad_2d.dtype)
                        if cache_box is not None:
                            cache_box["key"] = key
                            cache_box["w"] = w_q
                grad_x = (grad_2d @ w_q).view_as(x)

            if ctx.needs_input_grad[1]:
                # Exact STE: dL/dW = dL/dW_q = grad_out^T @ x
                grad_w = (grad_2d.float().T @ x_2d.float()).to(weight.dtype)

            if bias is not None and ctx.needs_input_grad[2]:
                grad_b = grad_2d.float().sum(dim=0).to(bias.dtype)

            return grad_x, grad_w, grad_b, None, None, None, None, None

    def _compute_lora_w_base_q(base_weight, lora_A, lora_B, scaling: float, bits: int, group_size: int, scheme: str, blend: float, target_dtype, cache_box):
        key = (base_weight._version, lora_A._version, lora_B._version, round(blend, 6), target_dtype) if cache_box is not None else None
        if cache_box is not None and cache_box.get("key") == key:
            return cache_box["w"]
        # Use native base_weight dtype (BF16 Tensor Cores on GPU) for B @ A when low-precision
        if base_weight.dtype in (torch.bfloat16, torch.float16):
            delta_w = (lora_B.detach().to(base_weight.dtype) @ lora_A.detach().to(base_weight.dtype)) * scaling
            w_eff = base_weight.detach() + delta_w
            w_q = fake_quantize_weight_tensor(w_eff, bits=bits, group_size=group_size, scheme=scheme, blend=blend)
            w_base_q = (w_q - delta_w).to(target_dtype)
        else:
            delta_w = (lora_B.detach().float() @ lora_A.detach().float()) * scaling
            w_eff = base_weight.detach().float() + delta_w
            w_q = fake_quantize_weight_tensor(w_eff, bits=bits, group_size=group_size, scheme=scheme, blend=blend)
            w_base_q = (w_q - delta_w).to(target_dtype)
        if cache_box is not None:
            cache_box["key"] = key
            cache_box["w"] = w_base_q
        return w_base_q

    class _QATLoRAMergedLinearFn(torch.autograd.Function):
        """Memory-efficient STE linear op for merged LoRA weights `Q(W_base + scaling * B @ A)`.

        Forward computes:
            y = x @ (Q(W_eff) - s * B @ A)^T + bias + s * (x_drop @ A^T) @ B^T
        which equals `x @ Q(W_eff)^T + bias` identically when `x_drop == x` (dropout=0 or eval),
        while preserving `lora_dropout` cleanly during training and computing rank-`r`
        LoRA gradients without ever materializing a `(d_out, d_in)` gradient buffer or
        persisting a duplicate weight tensor across layers.
        """

        @staticmethod
        def forward(
            ctx,
            x,
            x_drop,
            base_weight,
            bias,
            lora_A,
            lora_B,
            scaling: float,
            bits: int,
            group_size: int,
            scheme: str,
            blend: float,
            cache_box,
        ):
            with torch.no_grad():
                w_base_q = _compute_lora_w_base_q(
                    base_weight, lora_A, lora_B, scaling, bits, group_size, scheme, blend, x.dtype, cache_box
                )

            b_cast = bias.to(x.dtype) if bias is not None else None
            out_base = F.linear(x, w_base_q, b_cast)
            out_lora = F.linear(
                F.linear(x_drop, lora_A.to(x_drop.dtype)),
                lora_B.to(x_drop.dtype),
            ) * scaling
            out = out_base + out_lora

            ctx.save_for_backward(x, x_drop, base_weight, bias, lora_A, lora_B)
            ctx.qat_params = (scaling, bits, group_size, scheme, blend, cache_box)
            return out

        @staticmethod
        def backward(ctx, grad_out):
            x, x_drop, base_weight, bias, lora_A, lora_B = ctx.saved_tensors
            scaling, bits, group_size, scheme, blend, cache_box = ctx.qat_params

            grad_x = grad_x_drop = grad_base_w = grad_b = grad_A = grad_B = None
            grad_2d = grad_out.reshape(-1, grad_out.shape[-1])
            x_drop_2d = x_drop.reshape(-1, x_drop.shape[-1])

            if ctx.needs_input_grad[0]:
                with torch.no_grad():
                    w_base_q = _compute_lora_w_base_q(
                        base_weight, lora_A, lora_B, scaling, bits, group_size, scheme, blend, grad_2d.dtype, cache_box
                    )
                grad_x = (grad_2d @ w_base_q).view_as(x)

            # Rank-r LoRA path gradients (g_B has shape [N, r])
            need_g_b_proj = ctx.needs_input_grad[1] or ctx.needs_input_grad[4]
            g_b_proj = None
            if need_g_b_proj:
                g_b_proj = grad_2d.float() @ lora_B.float()

            if ctx.needs_input_grad[1]:
                grad_x_drop = ((g_b_proj @ lora_A.float()) * scaling).to(x_drop.dtype).view_as(x_drop)

            if ctx.needs_input_grad[2]:
                x_2d = x.reshape(-1, x.shape[-1])
                grad_base_w = (grad_2d.float().T @ x_2d.float()).to(base_weight.dtype)

            if bias is not None and ctx.needs_input_grad[3]:
                grad_b = grad_2d.float().sum(dim=0).to(bias.dtype)

            if ctx.needs_input_grad[4]:
                grad_A = ((g_b_proj.T @ x_drop_2d.float()) * scaling).to(lora_A.dtype)

            if ctx.needs_input_grad[5]:
                x_a_proj = x_drop_2d.float() @ lora_A.float().T  # [N, r]
                grad_B = ((grad_2d.float().T @ x_a_proj) * scaling).to(lora_B.dtype)

            return grad_x, grad_x_drop, grad_base_w, grad_b, grad_A, grad_B, None, None, None, None, None, None

    return _QATFullLinearFn, _QATLoRAMergedLinearFn


def _should_exclude(name: str, exclude_patterns: tuple[str, ...]) -> bool:
    low = name.lower()
    return any(pat in low for pat in exclude_patterns)


def _is_peft_lora_linear(mod: Any) -> bool:
    return (
        hasattr(mod, "base_layer")
        and hasattr(mod, "lora_A")
        and hasattr(mod, "lora_B")
        and hasattr(mod, "scaling")
        and hasattr(mod, "active_adapters")
        and hasattr(mod.base_layer, "weight")
        and getattr(mod.base_layer.weight, "ndim", 0) == 2
    )


class QATController:
    """Reversible QAT controller managing fake-quantization state across all wrapped linear layers."""

    def __init__(self, config: QATConfig) -> None:
        config.validate()
        self.config = config
        self.active: bool = False
        self.blend: float = 0.0
        self._wrapped: list[tuple[str, Any, Any, str]] = []
        self._caches: list[dict[str, Any]] = []
        self._quantized_params: int = 0

    def clear_cache(self) -> None:
        for box in self._caches:
            box.clear()

    def set_enabled(self, enabled: bool, blend: float = 1.0) -> None:
        self.active = bool(enabled) and (blend > 0.0)
        self.blend = float(blend) if self.active else 0.0
        if not self.active:
            self.clear_cache()

    def set_progress(self, progress: float) -> tuple[bool, float]:
        b = self.config.compute_blend(progress)
        self.blend = b
        self.active = b > 0.0
        if not self.active:
            self.clear_cache()
        return self.active, self.blend

    def detach(self) -> None:
        """Restore original forward methods on all wrapped modules (safe before save/merge)."""
        for _name, mod, orig_forward, _kind in self._wrapped:
            mod.forward = orig_forward
        self._wrapped.clear()
        self.clear_cache()
        self._caches.clear()
        self.active = False
        self.blend = 0.0

    def stats(self) -> dict[str, Any]:
        lora_n = sum(1 for _, _, _, k in self._wrapped if k == "lora")
        full_n = sum(1 for _, _, _, k in self._wrapped if k == "full")
        return {
            **self.config.to_manifest(),
            "active": self.active,
            "blend": round(self.blend, 4),
            "lora_layers": lora_n,
            "full_layers": full_n,
            "total_wrapped_layers": len(self._wrapped),
            "quantized_params": self._quantized_params,
        }


def attach_qat(model: Any, config: QATConfig) -> QATController:
    """Attach reversible fake-quantization QAT to all eligible text linear layers of `model`.

    Automatically detects PEFT LoRA linear modules (quantizing merged `W_base + s * B @ A`)
    and falls back to plain `nn.Linear` for full-parameter SFT, while skipping `lm_head`,
    embeddings, vision/audio towers, and tiny projections.
    """
    import torch.nn as nn

    controller = QATController(config)
    if not config.enabled:
        return controller

    full_fn, lora_fn = _build_autograd_fns()

    # Collect PEFT LoRA modules first so we do NOT double-wrap their child `base_layer` / `lora_A` / `lora_B`.
    lora_child_ids: set[int] = set()
    lora_targets: list[tuple[str, Any]] = []
    for name, mod in model.named_modules():
        if _should_exclude(name, config.exclude_patterns):
            continue
        if _is_peft_lora_linear(mod):
            lora_targets.append((name, mod))
            for child in mod.modules():
                if child is not mod:
                    lora_child_ids.add(id(child))

    # Wrap PEFT LoRA linear layers
    for name, mod in lora_targets:
        base_w = mod.base_layer.weight
        if base_w.shape[1] < max(1, min(config.group_size, 16)):
            continue
        orig_forward = mod.forward
        cache_box: dict[str, Any] | None = {} if config.cache_step else None
        if cache_box is not None:
            controller._caches.append(cache_box)

        def make_lora_forward(m: Any, orig: Any, cbox: dict[str, Any] | None):
            def qat_lora_forward(x: Any, *args: Any, **kwargs: Any) -> Any:
                if (not controller.active) or (controller.blend <= 0.0) or args or kwargs:
                    return orig(x, *args, **kwargs)
                if getattr(m, "disable_adapters", False):
                    return orig(x)
                if getattr(m, "merged", False):
                    return full_fn.apply(
                        x,
                        m.base_layer.weight,
                        m.base_layer.bias,
                        config.bits,
                        config.group_size,
                        config.scheme,
                        controller.blend,
                        cbox,
                    )
                active_adapters = getattr(m, "active_adapters", [])
                if len(active_adapters) != 1:
                    return orig(x)
                adapter = active_adapters[0]
                if adapter not in m.lora_A or adapter not in m.lora_B:
                    return orig(x)
                lora_a_mod = m.lora_A[adapter]
                lora_b_mod = m.lora_B[adapter]
                scaling = float(m.scaling[adapter])
                dropout_mod = m.lora_dropout[adapter] if hasattr(m, "lora_dropout") and adapter in m.lora_dropout else None
                x_drop = dropout_mod(x) if (dropout_mod is not None and m.training) else x
                return lora_fn.apply(
                    x,
                    x_drop,
                    m.base_layer.weight,
                    m.base_layer.bias,
                    lora_a_mod.weight,
                    lora_b_mod.weight,
                    scaling,
                    config.bits,
                    config.group_size,
                    config.scheme,
                    controller.blend,
                    cbox,
                )

            return qat_lora_forward

        mod.forward = make_lora_forward(mod, orig_forward, cache_box)
        controller._wrapped.append((name, mod, orig_forward, "lora"))
        controller._quantized_params += int(base_w.numel())

    # If no LoRA layers were found (full SFT), wrap eligible plain nn.Linear layers.
    if not lora_targets:
        for name, mod in model.named_modules():
            if id(mod) in lora_child_ids or _should_exclude(name, config.exclude_patterns):
                continue
            if isinstance(mod, nn.Linear) and mod.weight.ndim == 2:
                if mod.weight.shape[1] < max(1, min(config.group_size, 16)):
                    continue
                orig_forward = mod.forward
                cache_box = {} if config.cache_step else None
                if cache_box is not None:
                    controller._caches.append(cache_box)

                def make_full_forward(m: Any, orig: Any, cbox: dict[str, Any] | None):
                    def qat_full_forward(x: Any) -> Any:
                        if (not controller.active) or (controller.blend <= 0.0):
                            return orig(x)
                        return full_fn.apply(
                            x,
                            m.weight,
                            m.bias,
                            config.bits,
                            config.group_size,
                            config.scheme,
                            controller.blend,
                            cbox,
                        )

                    return qat_full_forward

                mod.forward = make_full_forward(mod, orig_forward, cache_box)
                controller._wrapped.append((name, mod, orig_forward, "full"))
                controller._quantized_params += int(mod.weight.numel())

    # Initialize starting state (progress=0.0)
    controller.set_progress(0.0)
    return controller


def make_hf_trainer_callback(controller: QATController) -> Any:
    """Create a HuggingFace `TrainerCallback` that drives QAT schedule progression."""
    from transformers import TrainerCallback

    class QATScheduleCallback(TrainerCallback):
        def __init__(self, ctrl: QATController) -> None:
            self.ctrl = ctrl
            self._logged_start = False
            self._logged_full = False

        def on_step_begin(self, args, state, control, **kwargs):
            max_steps = max(1, int(state.max_steps or 1))
            progress = state.global_step / (max_steps - 1) if max_steps > 1 else 1.0
            active, blend = self.ctrl.set_progress(progress)
            if active and not self._logged_start:
                self._logged_start = True
                print(
                    f"  [QAT] Activated at step {state.global_step}/{max_steps} "
                    f"(progress={progress:.2f}, bits={self.ctrl.config.bits}, "
                    f"group_size={self.ctrl.config.group_size}, scheme={self.ctrl.config.scheme}, "
                    f"blend={blend:.2f})",
                    flush=True,
                )
            if active and blend >= 1.0 and not self._logged_full:
                self._logged_full = True
                if self.ctrl.config.ramp_ratio > 1e-9:
                    print(
                        f"  [QAT] Reached full blend=1.0 at step {state.global_step}/{max_steps}",
                        flush=True,
                    )
            return control

    return QATScheduleCallback(controller)
