# 글 작성 역할과 실행 증거

글 작성 모델은 공모전 게이트의 writing_models 설정으로 역할별로 정한다. 공개 코드에는 운영자의 개인 모델 정책을 넣지 않는다. 에이전트 실행은 omp만 사용한다. 모델 목록 등록, 요청 인자의 모델명, 모델이 본문에서 주장한 정체성은 실제 작업 증거를 대신하지 않는다.

## 후보 생성

`python3 -B -m controllers.writing`은 daemon이 아닌 한 번의 글 작업 도구다. 공모전 세션에서도 사용할 수 있다. 실행 경로가 하네스 모듈을 찾도록 하네스 루트에서 실행하며 `ACH_HOME`·`ACH_BIN`은 기존 하네스 경로를 따른다.

요청 파일을 공모전의 `.private/`에 만든다. `run_id`는 새 작업에 부여한 UUID이며 같은 id로 실행을 반복할 수 없다. `model`은 omp에서 확인한 정확한 provider/model 식별자이고 아래 자리표시는 실제 값으로 바꿔야 한다. 별칭·역할명·wildcard는 받지 않는다.

```json
{
  "run_id": "<UUID>",
  "stage": "edit",
  "model": "<provider>/<configured model id>",
  "source": "docs/manuscript.md",
  "instructions": ".private/editor-instructions.md"
}
```

`stage: draft`는 `gate.writing_models.draft`, `stage: edit`는 `gate.writing_models.edit`의 허용 패턴을 검사한다. 정책이 없으면 실행하지 않는다. 값은 provider/model 또는 `*` wildcard 패턴의 배열이며, 실제 요청은 정확한 provider/model 식별자여야 한다. 초안의 `source`는 확인된 자료·개요, 편집의 `source`는 검토된 기준본이다. 입력 두 파일은 공모전 폴더 안의 UTF-8 일반 파일이어야 하며 symlink는 거절한다. 지시 파일에는 목표·형식·보존해야 할 수치·출처·표 구조를 적는다. 개인정보·credential을 보내지 않는다.

```sh
python3 -B -m controllers.writing run --id <검증한-id> --file <요청-JSON>
```

도구는 다음 순서로 동작한다.

1. `ach contract`의 omp-only 계약과 `ach show`를 확인한다. `running`이며 기존 제출 기록이 없는 항목만 받는다. 레지스트리를 쓰지 않는다.
2. `.private/writing/<run_id>/`를 새로 만들고 입력 사본·지시문·이번 호출 전용 설정·`dispatching` receipt를 저장한다. 이미 존재하는 디렉터리는 재실행하지 않는다.
3. omp를 한 번 호출한다. 전역 설정을 바꾸지 않고 이번 호출의 overlay에서 `retry.enabled`, `retry.modelFallback`, `retry.usageAwareFallback`, `contextPromotion.enabled`를 모두 끈다. `--no-prewalk`도 지정한다. 무도구·무확장·새 작업 폴더에서 JSON 이벤트 출력을 받으며 입력 파일을 직접 고치게 하지 않는다.
4. 종료 코드 0, 완료 이벤트, 한 개의 정상 assistant 응답, 실제 `message_end.message.provider/model`과 요청 모델의 정확한 일치, 비어 있지 않은 본문을 확인한다. 잘못된 모델, 재시도 응답 묶음, 오류·잘린 응답·불명 종료는 후보로 채택하지 않는다.
5. 통과한 응답 본문만 `candidate.md`로 저장한다. receipt는 요청/실제 모델, 실행 시각, 입력·지시문·raw stdout/stderr·후보 해시를 연결한다. 원본은 덮어쓰지 않고 `review_required: true`, `adopted: false`를 유지한다.

## 실패와 관측의 구분

- `USAGE_PRICING_REQUIRED`는 `pricing_required`, `Insufficient credits`는 `insufficient_credits`로 기록한다. 목록에 모델이 있어도 해당 호출은 차단된 것이다. 추가 결제나 다른 공급자·모델·CLI로 자동 전환하지 않는다.
- 시간 초과는 `execution_unknown`이다. 동일 run_id를 다시 실행하거나 새 id로 자동 재시도하지 않는다.
- 실행 가능한 모델이라는 일반 상태를 저장하지 않는다. 성공도 `succeeded_for_recorded_run`이며 해당 시각의 한 호출에 한정된다.
- raw 응답과 오류는 0600 로컬 파일에만 남긴다. 공개 출력에는 본문·오류 원문 대신 안정된 코드와 해시를 남긴다.

## 검수와 채택

```sh
python3 -B -m controllers.writing check --dir <공모전>/.private/writing/<run_id>
```

`check`는 raw 이벤트와 파일 해시를 다시 검사한다. receipt의 성공 문구만 믿지 않으며, 모델 불일치·증거 수정·후보 변경은 거절한다. 이는 로컬 실행 메타데이터의 일관성 검사다. provider 내부 구현의 원격 attestation이나 내용·문체 품질 검사는 아니다.

표준 `.private/writing/<run_id>` 경로의 검증에 성공하면 `evidence` 파일 목록도 반환한다. 이 목록 전체를 readiness의 해당 `draft_execution` 또는 `editor_execution` 증거로 연결한다. 입력·지시문·raw 이벤트·후보·모델 정책·fallback 설정·receipt 중 일부만 제출하면 실행 증거 검사가 실패한다.

`verified: true` 뒤에도 `guarded_check.py`, 수치·인용·의미·서식 직접 대조, 필요 시 전 페이지 렌더 검수가 필요하다. 이 검수까지 통과한 후보만 호출 세션이 채택하고, `JUDGE.md`에 run_id·실제 모델·receipt 위치·후보/채택본 해시·검수 결과를 남긴다. 기준본 유지가 필요하면 실패 이유를 기록하며 지정 모델 편집 완료로 표시하지 않는다. 이미 제출된 작품에는 이 절차를 소급 실행하지 않는다.
