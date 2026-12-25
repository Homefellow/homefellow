"""Schedule checks and optional PyTorch tensor tests for fake quantization."""

import unittest

from qat import QATConfig, fake_quantize_ste, fake_quantize_weight_tensor

try:
    import torch
    import torch.nn as nn
    import torch.nn.functional as F

    HAS_TORCH = True
except ImportError:
    HAS_TORCH = False


class TestQATConfigAndSchedule(unittest.TestCase):
    def test_validation(self) -> None:
        QATConfig(enabled=True, bits=4, group_size=32, scheme="asym", start_ratio=0.5, ramp_ratio=0.05).validate()
        QATConfig(enabled=True, bits=3, group_size=64, scheme="sym", start_ratio=0.0, ramp_ratio=0.0).validate()
        with self.assertRaises(ValueError):
            QATConfig(enabled=True, bits=1).validate()
        with self.assertRaises(ValueError):
            QATConfig(enabled=True, scheme="weird").validate()
        with self.assertRaises(ValueError):
            QATConfig(enabled=True, start_ratio=1.5).validate()

    def test_schedule_hard_switch(self) -> None:
        cfg = QATConfig(enabled=True, start_ratio=0.5, ramp_ratio=0.0)
        self.assertEqual(cfg.compute_blend(0.0), 0.0)
        self.assertEqual(cfg.compute_blend(0.49), 0.0)
        self.assertEqual(cfg.compute_blend(0.50), 1.0)
        self.assertEqual(cfg.compute_blend(1.0), 1.0)

    def test_schedule_smooth_ramp(self) -> None:
        cfg = QATConfig(enabled=True, start_ratio=0.5, ramp_ratio=0.1)
        self.assertEqual(cfg.compute_blend(0.49), 0.0)
        self.assertAlmostEqual(cfg.compute_blend(0.55), 0.5, places=6)
        self.assertAlmostEqual(cfg.compute_blend(0.60), 1.0, places=6)
        self.assertEqual(cfg.compute_blend(0.95), 1.0)

    def test_disabled_always_zero(self) -> None:
        cfg = QATConfig(enabled=False, start_ratio=0.0, ramp_ratio=0.0)
        self.assertEqual(cfg.compute_blend(0.0), 0.0)
        self.assertEqual(cfg.compute_blend(1.0), 0.0)


@unittest.skipUnless(HAS_TORCH, "PyTorch not installed in this Python environment")
class TestPyTorchQATMathAndAutograd(unittest.TestCase):
    def test_fake_quant_grid_and_padding(self) -> None:
        torch.manual_seed(0)
        # Non-divisible in_features (50 with group_size=32)
        w = torch.randn(16, 50)
        for scheme in ("asym", "sym"):
            for bits in (3, 4):
                wq = fake_quantize_weight_tensor(w, bits=bits, group_size=32, scheme=scheme, blend=1.0)
                self.assertEqual(wq.shape, w.shape)
                self.assertEqual(wq.dtype, w.dtype)
                # Quantization error must be bounded and strictly smaller at 4-bit than 3-bit
                err = (wq - w).abs().mean().item()
                self.assertGreater(err, 0.0)
                self.assertLess(err, 0.35)
                # Blend=0 returns exact original tensor
                w0 = fake_quantize_weight_tensor(w, bits=bits, group_size=32, scheme=scheme, blend=0.0)
                self.assertTrue(torch.equal(w0, w))
                # Blend=0.5 is exact midpoint
                w_half = fake_quantize_weight_tensor(w, bits=bits, group_size=32, scheme=scheme, blend=0.5)
                self.assertTrue(torch.allclose(w_half, 0.5 * w + 0.5 * wq, atol=1e-6))

        err3 = (fake_quantize_weight_tensor(w, bits=3, group_size=32, scheme="asym") - w).abs().mean().item()
        err4 = (fake_quantize_weight_tensor(w, bits=4, group_size=32, scheme="asym") - w).abs().mean().item()
        self.assertLess(err4, err3)

    def test_full_linear_ste_equivalence(self) -> None:
        from qat import attach_qat

        torch.manual_seed(7)
        lin_qat = nn.Linear(64, 48, bias=True)
        lin_ref = nn.Linear(64, 48, bias=True)
        lin_ref.load_state_dict(lin_qat.state_dict())

        ctrl = attach_qat(lin_qat, QATConfig(enabled=True, bits=4, group_size=32, scheme="asym", start_ratio=0.0, ramp_ratio=0.0))
        self.assertEqual(ctrl.stats()["full_layers"], 1)

        x1 = torch.randn(3, 5, 64, requires_grad=True)
        x2 = x1.detach().clone().requires_grad_(True)

        y1 = lin_qat(x1)
        w_ref_q = fake_quantize_ste(lin_ref.weight, bits=4, group_size=32, scheme="asym", blend=1.0)
        y2 = F.linear(x2, w_ref_q, lin_ref.bias)

        self.assertTrue(torch.allclose(y1, y2, atol=1e-5))
        grad_out = torch.randn_like(y1)
        y1.backward(grad_out)
        y2.backward(grad_out)

        self.assertTrue(torch.allclose(x1.grad, x2.grad, atol=1e-5))
        self.assertTrue(torch.allclose(lin_qat.weight.grad, lin_ref.weight.grad, atol=1e-5))
        self.assertTrue(torch.allclose(lin_qat.bias.grad, lin_ref.bias.grad, atol=1e-5))

        ctrl.detach()
        self.assertTrue(torch.allclose(lin_qat(x1.detach()), F.linear(x1.detach(), lin_ref.weight, lin_ref.bias), atol=1e-6))

    def test_lora_merged_qat_ste_equivalence_and_mixed_dtype(self) -> None:
        from qat import attach_qat

        class MockPeftLoraLinear(nn.Module):
            def __init__(self, in_f: int, out_f: int, r: int = 8, alpha: float = 16.0, dtype=torch.float32):
                super().__init__()
                self.base_layer = nn.Linear(in_f, out_f, bias=True).to(dtype)
                self.base_layer.weight.requires_grad_(False)
                self.base_layer.bias.requires_grad_(False)
                self.lora_A = nn.ModuleDict({"default": nn.Linear(in_f, r, bias=False)})
                self.lora_B = nn.ModuleDict({"default": nn.Linear(r, out_f, bias=False)})
                nn.init.normal_(self.lora_B["default"].weight, std=0.05)
                self.lora_dropout = nn.ModuleDict({"default": nn.Identity()})
                self.scaling = {"default": alpha / r}
                self.active_adapters = ["default"]
                self.disable_adapters = False
                self.merged = False

            def forward(self, x):
                out = self.base_layer(x)
                if not self.disable_adapters:
                    out = out + self.lora_B["default"](self.lora_A["default"](self.lora_dropout["default"](x.float()))).to(x.dtype) * self.scaling["default"]
                return out

        class ToyModel(nn.Module):
            def __init__(self):
                super().__init__()
                self.q_proj = MockPeftLoraLinear(64, 48, r=8, alpha=16.0)
                self.lm_head = nn.Linear(48, 32, bias=False)
                self.vision_proj = nn.Linear(64, 48, bias=False)

        torch.manual_seed(42)
        m = ToyModel()
        ctrl = attach_qat(m, QATConfig(enabled=True, bits=4, group_size=32, scheme="asym", start_ratio=0.0, ramp_ratio=0.0))
        st = ctrl.stats()
        self.assertEqual(st["lora_layers"], 1)
        self.assertEqual(st["full_layers"], 0)
        self.assertEqual(st["total_wrapped_layers"], 1)  # lm_head and vision_proj excluded!

        x1 = torch.randn(2, 7, 64, requires_grad=True)
        x2 = x1.detach().clone().requires_grad_(True)

        # Reference explicit merged STE computation
        A_ref = m.q_proj.lora_A["default"].weight.detach().clone().requires_grad_(True)
        B_ref = m.q_proj.lora_B["default"].weight.detach().clone().requires_grad_(True)
        W_eff = m.q_proj.base_layer.weight.detach() + (B_ref @ A_ref) * m.q_proj.scaling["default"]
        W_q = fake_quantize_ste(W_eff, bits=4, group_size=32, scheme="asym", blend=1.0)
        y_ref = F.linear(x2, W_q, m.q_proj.base_layer.bias.detach())

        y_qat = m.q_proj(x1)
        self.assertTrue(torch.allclose(y_qat, y_ref, atol=1e-5))

        g = torch.randn_like(y_qat)
        y_qat.backward(g)
        y_ref.backward(g)

        self.assertTrue(torch.allclose(x1.grad, x2.grad, atol=1e-5))
        self.assertTrue(torch.allclose(m.q_proj.lora_A["default"].weight.grad, A_ref.grad, atol=1e-5))
        self.assertTrue(torch.allclose(m.q_proj.lora_B["default"].weight.grad, B_ref.grad, atol=1e-5))

        # Verify disable_adapters falls back cleanly to unquantized base_layer
        m.q_proj.disable_adapters = True
        with torch.no_grad():
            y_dis = m.q_proj(x1.detach())
            y_base = m.q_proj.base_layer(x1.detach())
        self.assertTrue(torch.allclose(y_dis, y_base, atol=1e-6))
        m.q_proj.disable_adapters = False

        # Verify mixed bfloat16 base + float32 LoRA works cleanly without dtype errors
        m_bf16 = MockPeftLoraLinear(64, 48, r=8, alpha=16.0, dtype=torch.bfloat16)
        ctrl_bf16 = attach_qat(m_bf16, QATConfig(enabled=True, bits=3, group_size=32, scheme="sym", start_ratio=0.0, ramp_ratio=0.0))
        xb = torch.randn(2, 4, 64, dtype=torch.bfloat16, requires_grad=True)
        yb = m_bf16(xb)
        self.assertEqual(yb.dtype, torch.bfloat16)
        yb.sum().backward()
        self.assertIsNotNone(m_bf16.lora_A["default"].weight.grad)
        self.assertIsNotNone(m_bf16.lora_B["default"].weight.grad)

        # Verify active lora_dropout produces finite gradients and respects training vs eval mode
        m_drop = MockPeftLoraLinear(64, 48, r=8, alpha=16.0)
        m_drop.lora_dropout["default"] = nn.Dropout(p=0.5)
        ctrl_drop = attach_qat(m_drop, QATConfig(enabled=True, bits=4, group_size=32, scheme="asym", start_ratio=0.0, ramp_ratio=0.0))
        m_drop.train()
        xd = torch.randn(2, 6, 64, requires_grad=True)
        yd = m_drop(xd)
        yd.sum().backward()
        self.assertTrue(torch.isfinite(xd.grad).all())
        self.assertTrue(torch.isfinite(m_drop.lora_A["default"].weight.grad).all())
        self.assertTrue(torch.isfinite(m_drop.lora_B["default"].weight.grad).all())

        # Verify progress schedule ramp transitions cleanly
        ctrl_drop.config.start_ratio = 0.5
        ctrl_drop.config.ramp_ratio = 0.2
        active0, blend0 = ctrl_drop.set_progress(0.25)
        self.assertFalse(active0)
        self.assertEqual(blend0, 0.0)
        active1, blend1 = ctrl_drop.set_progress(0.6)
        self.assertTrue(active1)
        self.assertAlmostEqual(blend1, 0.5, places=6)

        # Verify cache_step=True matches uncached output & auto-invalidates on in-place weight update
        m_c1 = MockPeftLoraLinear(64, 48, r=8, alpha=16.0)
        m_c2 = MockPeftLoraLinear(64, 48, r=8, alpha=16.0)
        m_c2.load_state_dict(m_c1.state_dict())
        c_uncached = attach_qat(m_c1, QATConfig(enabled=True, bits=4, group_size=32, scheme="asym", start_ratio=0.0, ramp_ratio=0.0, cache_step=False))
        c_cached = attach_qat(m_c2, QATConfig(enabled=True, bits=4, group_size=32, scheme="asym", start_ratio=0.0, ramp_ratio=0.0, cache_step=True))
        xc = torch.randn(2, 5, 64)
        self.assertTrue(torch.allclose(m_c1(xc), m_c2(xc), atol=1e-6))
        # Second call hits cache
        self.assertTrue(torch.allclose(m_c1(xc), m_c2(xc), atol=1e-6))
        # Simulate optimizer.step() in-place update -> _version increments -> cache must invalidate!
        with torch.no_grad():
            m_c1.lora_A["default"].weight.add_(0.25)
            m_c2.lora_A["default"].weight.add_(0.25)
        self.assertTrue(torch.allclose(m_c1(xc), m_c2(xc), atol=1e-6))
        c_uncached.detach()
        c_cached.detach()

        ctrl_drop.detach()
        ctrl_bf16.detach()
        ctrl.detach()


if __name__ == "__main__":
    unittest.main()
