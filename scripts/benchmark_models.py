#!/usr/bin/env python3
"""Evaluate HuggingFace sequence-classification models or local HTTP detector endpoints
on the exact same Chinho v2 test split (`split == 'test'`) and write real, verified
metrics directly into `data/benchmarks.json`.

No scores are ever fabricated or estimated. If a model fails to load or run, its entry
remains untouched as `PENDING_RUN`.

Examples:
    # Evaluate a fine-tuned HuggingFace classifier
    python scripts/benchmark_models.py \\
        --csv path/to/chinho_v2_dataset.csv \\
        --hf-model csebuetnlp/banglabert \\
        --entry-id banglabert \\
        --max-samples 1000

    # Evaluate a running HTTP endpoint (e.g. Chinho v2 Rust server)
    python scripts/benchmark_models.py \\
        --csv path/to/chinho_v2_dataset.csv \\
        --endpoint http://127.0.0.1:8080/api/detect \\
        --entry-id chinho-v2 \\
        --threshold 0.60
"""

from __future__ import annotations

import argparse
import json
import time
import urllib.request
from pathlib import Path
from typing import Dict, List, Optional, Tuple

import numpy as np
import pandas as pd
from sklearn.metrics import accuracy_score, f1_score

BENCHMARKS_PATH = Path(__file__).resolve().parents[1] / "data" / "benchmarks.json"


def compute_slice_metrics(
    labels: np.ndarray,
    preds: np.ndarray,
    categories: np.ndarray,
    word_counts: np.ndarray,
) -> Dict[str, object]:
    overall_f1 = float(f1_score(labels, preds, average="macro", zero_division=0))
    overall_acc = float(accuracy_score(labels, preds))

    banglish_mask = categories == "banglish"
    banglish_f1 = (
        float(f1_score(labels[banglish_mask], preds[banglish_mask], average="macro", zero_division=0))
        if banglish_mask.any()
        else None
    )

    poetry_human = (categories == "poetry") & (labels == 0)
    poetry_fpr = float(preds[poetry_human].mean()) if poetry_human.any() else None

    buckets = {
        "ultra_short": word_counts < 30,
        "short": (word_counts >= 30) & (word_counts < 60),
        "medium": (word_counts >= 60) & (word_counts < 120),
        "long": word_counts >= 120,
    }
    length_metrics = {}
    for name, mask in buckets.items():
        if mask.any():
            hm = mask & (labels == 0)
            length_metrics[name] = {
                "n": int(mask.sum()),
                "f1": round(float(f1_score(labels[mask], preds[mask], average="macro", zero_division=0)), 4),
                "human_fpr": round(float(preds[hm].mean()), 4) if hm.any() else None,
            }

    return {
        "overall_acc": round(overall_acc, 4),
        "overall_f1": round(overall_f1, 4),
        "banglish_f1": round(banglish_f1, 4) if banglish_f1 is not None else None,
        "poetry_fpr": round(poetry_fpr, 4) if poetry_fpr is not None else None,
        "by_length": length_metrics,
    }


def eval_hf_model(
    model_id: str,
    texts: List[str],
    threshold: float,
    batch_size: int = 8,
    max_len: int = 256,
) -> Tuple[np.ndarray, float]:
    import torch
    from transformers import AutoModelForSequenceClassification, AutoTokenizer

    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    tokenizer = AutoTokenizer.from_pretrained(model_id)
    model = AutoModelForSequenceClassification.from_pretrained(model_id).to(device)
    model.eval()

    probs: List[float] = []
    latencies_ms: List[float] = []

    with torch.no_grad():
        for i in range(0, len(texts), batch_size):
            batch = texts[i : i + batch_size]
            enc = tokenizer(
                batch,
                padding=True,
                truncation=True,
                max_length=max_len,
                return_tensors="pt",
            ).to(device)
            t0 = time.perf_counter()
            logits = model(**enc).logits
            dt = (time.perf_counter() - t0) * 1000.0
            latencies_ms.append(dt / len(batch))

            if logits.shape[-1] == 1:
                p = torch.sigmoid(logits.squeeze(-1)).cpu().numpy()
            else:
                p = torch.softmax(logits, dim=-1)[:, 1].cpu().numpy()
            probs.extend(float(x) for x in p)

    preds = (np.asarray(probs) >= threshold).astype(np.int64)
    return preds, float(np.mean(latencies_ms))


def eval_http_endpoint(
    endpoint: str,
    texts: List[str],
    threshold: float,
) -> Tuple[np.ndarray, float]:
    probs: List[float] = []
    latencies_ms: List[float] = []

    for txt in texts:
        req = urllib.request.Request(
            endpoint,
            data=json.dumps({"text": txt}).encode("utf-8"),
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        t0 = time.perf_counter()
        with urllib.request.urlopen(req, timeout=30) as resp:
            data = json.loads(resp.read().decode("utf-8"))
        dt = (time.perf_counter() - t0) * 1000.0
        latencies_ms.append(float(data.get("latency_ms", dt)))

        if "probability" in data:
            probs.append(float(data["probability"]))
        elif "ai_probability" in data:
            probs.append(float(data["ai_probability"]))
        else:
            raise ValueError(f"Unsupported response payload: {data}")

    preds = (np.asarray(probs) >= threshold).astype(np.int64)
    return preds, float(np.mean(latencies_ms))


def update_leaderboard(
    benchmarks_path: Path,
    entry_id: str,
    metrics: Dict[str, object],
    avg_latency_ms: float,
    source_desc: str,
) -> None:
    payload = json.loads(benchmarks_path.read_text(encoding="utf-8"))
    found = False
    for row in payload["leaderboard"]:
        if row["id"] == entry_id:
            row["overall_f1"] = metrics["overall_f1"]
            row["banglish_f1"] = metrics["banglish_f1"]
            row["poetry_fpr"] = metrics["poetry_fpr"]
            row["cpu_latency_ms"] = round(avg_latency_ms, 2)
            row["status"] = "VERIFIED"
            row["notes"] = f"Verified via scripts/benchmark_models.py ({source_desc})."
            found = True
            break

    if not found:
        payload["leaderboard"].append(
            {
                "id": entry_id,
                "model": source_desc,
                "type": "external",
                "params": "—",
                "size_mb": None,
                "overall_f1": metrics["overall_f1"],
                "banglish_f1": metrics["banglish_f1"],
                "poetry_fpr": metrics["poetry_fpr"],
                "cpu_latency_ms": round(avg_latency_ms, 2),
                "status": "VERIFIED",
                "notes": f"Verified via scripts/benchmark_models.py ({source_desc}).",
            }
        )

    benchmarks_path.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"Updated {benchmarks_path} entry '{entry_id}' -> VERIFIED")


def main() -> None:
    parser = argparse.ArgumentParser(description="Real benchmark runner -> data/benchmarks.json")
    parser.add_argument("--csv", required=True, help="Path to chinho_v2_dataset.csv")
    parser.add_argument("--entry-id", required=True, help="Leaderboard entry id in data/benchmarks.json")
    parser.add_argument("--hf-model", default=None, help="HuggingFace model id/path")
    parser.add_argument("--endpoint", default=None, help="HTTP POST /api/detect endpoint URL")
    parser.add_argument("--threshold", type=float, default=0.60)
    parser.add_argument("--batch-size", type=int, default=8)
    parser.add_argument("--max-samples", type=int, default=0, help="0 = full test split")
    parser.add_argument("--output", default=str(BENCHMARKS_PATH))
    args = parser.parse_args()

    if bool(args.hf_model) == bool(args.endpoint):
        raise SystemExit("Pass exactly one of --hf-model or --endpoint")

    df = pd.read_csv(args.csv, encoding="utf-8")
    test_df = df[df["split"].astype(str).str.lower() == "test"].reset_index(drop=True)
    if args.max_samples > 0 and args.max_samples < len(test_df):
        test_df = test_df.sample(n=args.max_samples, random_state=42).reset_index(drop=True)

    texts = test_df["text"].fillna("").astype(str).tolist()
    labels = test_df["label"].astype(np.int64).to_numpy()
    categories = test_df["category"].fillna("unknown").astype(str).str.lower().to_numpy()
    word_counts = (
        test_df["word_count"].to_numpy()
        if "word_count" in test_df.columns
        else np.array([len(t.split()) for t in texts], dtype=np.int64)
    )

    print(f"Evaluating on {len(texts):,} test rows...")
    if args.hf_model:
        preds, avg_lat = eval_hf_model(args.hf_model, texts, args.threshold, args.batch_size)
        desc = f"{args.hf_model}, n={len(texts)}, thr={args.threshold}"
    else:
        preds, avg_lat = eval_http_endpoint(args.endpoint, texts, args.threshold)
        desc = f"{args.endpoint}, n={len(texts)}, thr={args.threshold}"

    metrics = compute_slice_metrics(labels, preds, categories, word_counts)
    print(json.dumps({"metrics": metrics, "avg_latency_ms": round(avg_lat, 2)}, indent=2))
    update_leaderboard(Path(args.output), args.entry_id, metrics, avg_lat, desc)


if __name__ == "__main__":
    main()
