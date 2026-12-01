---
name: suno-download
description: "Suno로 만든 곡을 공모전 폴더로 받을 때 사용. 로그인된 Orca 내장 브라우저의 suno.com 탭에서 radialmonster/suno-downloader 콘솔 스크립트를 돌려 최근 N곡을 MP3·WAV·곡 정보·커버·스템으로 받고 SHA-256을 남긴다."
---

# Suno 곡 받기

Suno에서 생성한 곡을 공모전 폴더(`assets/music/` 등)로 옮기는 방법이다. 곡 생성은 이 스킬의 범위가 아니다. 생성은 Suno 화면에서 하고, 받기는 아래 스크립트로 한다.

## 구성

| 경로 | 내용 |
|---|---|
| `vendor/suno-console-download.js` | [radialmonster/suno-downloader](https://github.com/radialmonster/suno-downloader) 커밋 `fee475132b66fd5b37726dcdcdaaf49bd24255c6`(2026-08-17)의 콘솔 스크립트 원본. MIT 라이선스(`vendor/LICENSE`) |
| `scripts/suno_download.py` | 위 스크립트의 옵션을 정해 Orca 탭에 넣고 실행한 뒤, 받은 파일을 지정 폴더로 옮기고 SHA-256을 보고하는 실행기 |

<p>표 1. 스킬 구성</p>

원본 스크립트는 로그인된 브라우저 세션의 토큰으로 Suno API(`studio-api-prod.suno.com`)의 피드를 읽고, 피드가 돌려주는 음원 주소(Suno CDN)에서 파일을 받는다. 인증 정보를 Suno 밖으로 보내지 않는다. 실행기는 폴더 선택 창(`showDirectoryPicker`)을 끄고 원본의 브라우저 다운로드 방식을 쓴다. Orca 내장 브라우저는 이 다운로드를 묻지 않고 `~/Downloads`에 `<제목> [<클립 id>].<확장자>` 이름으로 저장하며, 실행기는 실행 중 새로 생긴 그 이름의 파일만 골라 옮긴다.

## 전제

1. 작업 환경의 브라우저(orca면 Orca 내장 브라우저)에 suno.com 탭이 있고 공모전에 쓸 계정으로 로그인돼 있다. 계정·로그인 방법은 `data/local-rules.md`를 따른다. 로그인이 풀린 탭이면 실행기가 종료 코드 3으로 멈춘다.
2. 여러 세션이 같은 Suno 계정을 쓰면 `data/local-rules.md`의 공유 자원 잠금을 잡은 뒤 실행하고, 끝나면 놓는다. 다른 세션의 Suno 다운로드가 `~/Downloads`에 섞이지 않게 하기 위해서다.
3. 받을 곡의 생성이 끝났다(Suno 화면에서 재생 가능). 생성 중인 클립은 피드에서 빠진다.

## 실행

탭의 `browserPageId`를 찾는다.

```bash
orca tab list --worktree all --json   # url이 suno.com인 탭의 browserPageId
```

방금 만든 곡 수만큼 `--limit`을 준다. 피드는 최신순이므로 `--limit 4`는 가장 최근에 완성된 클립 4개를 받는다. 한 번 생성에 클립이 2개씩 나오면 그 수를 모두 센다.

```bash
python3 <harness>/skills/suno-download/scripts/suno_download.py \
  --page <browserPageId> \
  --out <공모전 폴더>/assets/music/suno \
  --limit 4
```

| 옵션 | 기본값 | 뜻 |
|---|---|---|
| `--limit N` | 필수(1 이상) | 최신 클립 N개만 받는다. 계정 전체 받기는 지원하지 않는다 |
| `--format mp3\|wav\|both` | `mp3` | 받을 음원 형식 |
| `--allow-wav-conversion` | 꺼짐 | WAV를 고르면 필수. 저장된 WAV가 없으면 Suno 변환을 요청하므로 원본 스크립트가 확인 창을 띄우고, 이 옵션이 있을 때만 수락한다 |
| `--stems` | 꺼짐 | 이미 만든 스템을 함께 받는다. 스템을 새로 생성하지 않는다 |
| `--cover` | 꺼짐 | 커버 이미지를 함께 받는다 |
| `--no-info` | 꺼짐 | 곡 정보 `.txt`(스타일·가사·모델·생성 시각·제작자)를 받지 않는다. 기본으로 받는다 |
| `--library` | 꺼짐 | 라이브러리 피드도 읽는다. 라이브러리에는 다른 제작자의 곡을 '좋아요'한 것도 섞이므로 공모전 작업에서는 쓰지 않는다 |
| `--log 파일` | 없음 | 한 줄 요약(시각, 폴더, 옵션, 상태, 파일 수)을 덧붙인다. `data/local-rules.md`가 정한 Suno 기록 파일이 있으면 그 경로를 준다 |
| `--timeout 초` | `1800` | 넘기면 Stop을 누르고 실패로 끝낸다 |
| `--print-script 파일` | 없음 | 옵션을 반영한 스크립트만 써 두고 브라우저는 건드리지 않는다 |

<p>표 2. 실행기 옵션</p>

MIDI는 Suno 크레딧을 쓸 수 있어 실행기에서 고를 수 없다.

## 결과 확인

실행기는 JSON 하나를 출력한다. `ok`는 원본 스크립트의 마지막 상태가 `Done.`이고 실패 0건이며 이름 충돌이 없을 때만 `true`다. 종료 코드는 성공 0, 실패 1, 로그인 필요 3이다.

- `files[]`: 옮긴 파일의 경로·바이트·SHA-256. 같은 이름·같은 내용의 파일이 이미 있으면 `existing: true`로 표시하고 다운로드 사본을 지운다.
- `conflicts[]`: 같은 이름에 내용이 다른 파일이 이미 있어 옮기지 않은 것. 다운로드 사본은 `~/Downloads`에 남는다.
- `status`: 원본 패널의 마지막 상태 문구. `N downloaded, N skipped, N failed`가 들어 있다.
- `credits_before`·`credits_after`: 실행 전후 패널의 크레딧 표시. WAV 변환을 수락했으면 차이를 제작 기록에 적는다.

받은 뒤에는 `ffprobe`로 길이·코덱을 확인하고, `files[]`의 경로·SHA-256과 `.txt`의 모델·생성 시각을 공모전의 AI 활용 기록(소재 라이선스 표, 프롬프트 기록)에 옮긴다.

## 권리와 이용 조건

- 받은 곡의 이용 권한은 생성 당시 계정 요금제와 Suno 이용약관을 따른다. 원본 스크립트 README도 상업적 이용 가능 여부는 사용자가 확인할 책임이라고 적는다. 공고가 상업적 이용 가능 음원이나 특정 요금제를 요구하면 생성 시각의 요금제를 기록하고, 충족 여부가 불명확하면 제출 준비 기록 `blockers`에 적는다.
- 이 스크립트는 Suno 화면의 다운로드 버튼이 아니라 피드의 음원 주소로 받는다. 화면의 다운로드 횟수 제한과 별개로 동작하므로, 그 제한을 피하려는 목적으로 쓰는 것이 이용약관에 맞는지는 운영자가 판단한다. 운영자 규칙이 없으면 화면 다운로드가 막힌 상황에서 이 스크립트로 대신 받기 전에 사용자에게 묻는다.

## 원본 갱신

원본 스크립트를 새 커밋으로 바꿀 때는 `vendor/suno-console-download.js`와 `vendor/LICENSE`를 함께 바꾸고 표 1의 커밋을 고친다. 실행기는 원본의 `FORMAT`, `LIMIT`, `INCLUDE_LIBRARY`, `INCLUDE_WORKSPACE`, `INCLUDE_STEMS`, `INCLUDE_INFO`, `INCLUDE_COVER` 상수 줄과 패널 요소 id(`suno-bulk-downloader-panel`, `suno-dl-btn`, `suno-dl-status`, `suno-dl-credits`), 브라우저 다운로드 파일 이름 규칙에 기대므로, 바꾼 뒤 `--print-script`로 상수 치환이 되는지 확인하고 한 곡(`--limit 1`)으로 시험한다.
