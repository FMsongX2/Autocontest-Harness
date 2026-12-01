# Quality, mandatory evidence and approval blockers

A final quality verdict is scoped to what its evaluator saw. A blinded manuscript review cannot prove model execution, required attestations, rendering, or submission readiness when those artifacts were absent from its packet. `approval-status` reports the final `quality_verdict` separately from `eligible` and the existing readiness/approval fields.

Declare required workflow evidence in the gate, from explicit operator requirements and the actual notice/form:

```json
{
  "required_evidence": ["draft_execution", "editor_execution", "required_attestation"],
  "writing_models": {
    "draft": ["provider/draft-model"],
    "edit": ["provider/editor-model"]
  },
  "ai_disclosure": {"required": false}
}
```

Model choices are operator configuration, not a hard-coded personal preference in the public harness. A role's list accepts exact provider/model ids or `*` patterns; the execution request itself must name one exact id. Missing policy cannot authorize a writing run. Existing gates/records are not retrospectively migrated.

Readiness may include `evidence`, a map from each required id to file artifacts `{path, sha256}`. Missing or changed evidence blocks both explicit and delegated approval independently of the latest score and cannot be bypassed by a score override. Required writing execution proofs contain the bounded helper's receipt, input, prompt, candidate, raw stdout/stderr, model-policy snapshot and fallback-disabled overlay. The core checks contest/revision, actual/requested model against the gate, completion metadata and all file hashes. This verifies local evidence consistency, not provider-side remote attestation or literary quality. Semantic review/required declarations still need their own evidence.

Provider/user/agent ownership is optional structured metadata, never guessed from private prose:

```json
{
  "submission_ready": false,
  "needs_user_input": false,
  "blockers": ["The required editor provider is blocked"],
  "blocker_details": [{"index": 0, "owner": "provider_block", "code": "editor_unavailable"}]
}
```

Each detail refers to an existing blocker index. `owner` is `user_decision`, `agent_action`, or `provider_block`; `code` is a bounded ASCII identifier. The status's `blocking_groups` contains codes only. Classification does not remove blockers or waive evidence, and provider failure need not be mislabeled as a user content decision. Old blocker text remains readable but is not parsed into new policy.

AI disclosure: when the notice/form does not require disclosure, do not add an unsolicited statement to the deliverable/email or invent a disclosure-choice blocker. Prohibitions, restrictions and required questions still apply. A required `ai_disclosure` check needs `ai_disclosure.required=true` and a nonempty official `source`; otherwise the gate is refused. Structured `ai_disclosure*` blockers also require that declared rule. Internal model execution records remain mandatory when configured, regardless of whether public disclosure is required.

Persona: `--persona-ok` admits an intentional-text exception at the transition into awaiting approval. It does not grant delegated submission approval. `approval-status.persona_policy.transition_exception_grants_delegated_approval` is false, and automatic approval still checks current findings. The CLI test uses anonymous fictional dialogue to verify this boundary. Never infer an automatic approval from history-note prose, rewrite an existing manuscript, or change old submissions to make this status green.
