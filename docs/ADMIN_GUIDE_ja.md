# 管理者ガイド

このガイドは、研究室に lab-resource-manager を導入する管理者向けのドキュメントです。

## セットアップ

### 1. 環境変数の設定

systemdデプロイの場合、`/etc/default/lab-resource-manager` を作成:

```env
# リポジトリ設定（デフォルト実装: Google Calendar）
GOOGLE_SERVICE_ACCOUNT_KEY=/etc/lab-resource-manager/service-account.json

# リソース設定
RESOURCE_CONFIG=/etc/lab-resource-manager/resources.toml

# データファイル
IDENTITY_LINKS_FILE=/var/lib/lab-resource-manager/identity_links.json

# Slackボット設定
SLACK_BOT_TOKEN=xoxb-your-bot-token-here
SLACK_APP_TOKEN=xapp-your-app-token-here

# ログ設定
RUST_LOG=info
```

開発時はシェルの環境変数として設定できます。

**注意**: 通知設定は `config/resources.toml` でリソースごとに設定します。

**Slackボットなしで動かす場合**: `SLACK_BOT_TOKEN` と `SLACK_APP_TOKEN` を両方とも書かずにおきます。
予約変更の通知（`resources.toml` の通知先へ送るもの）とMCPサーバーは動き続けます。
スラッシュコマンドには応答せず、実利用の監視（`GPU_USAGE_REPORTS_DIR`）も動きません。監視は予約者へSlackで知らせるためです。
2つのトークンの片方だけを設定すると、書き忘れとみなして起動を止めます。

### 2. Slackアプリの設定（App Manifest）

必要なスラッシュコマンドとスコープは、`deploy/slack-app-manifest.ja.example.yaml`（または `.json`）に
まとめてあります。説明文が英語の版は `deploy/slack-app-manifest.example.yaml` です。ここに登録されていないコマンドは、ボットが動作していてもSlackに現れません。

**新規に作る場合**: [api.slack.com/apps](https://api.slack.com/apps) → Create New App →
From an app manifest を選び、このファイルの内容を貼り付けます。

**既存のアプリを更新する場合**: 対象アプリ → App Manifest を開き、差分を反映します。
コマンドが増えたときは、この操作をしないとSlack側に現れません。

名前・説明・色は例なので、導入先に合わせて変えて構いません。スラッシュコマンドとスコープは
ボットが動くための条件であり、変えると動作しなくなります。

マニフェストはコードから生成しています。手元で作り直すには次を実行します。

```bash
cargo run --bin slack-app-manifest -- --format yaml --lang ja
cargo run --bin slack-app-manifest -- --format json --lang ja
```

`--lang` は説明文の言語だけを切り替えます。コマンドとスコープはどちらでも同じです。

必要なBotトークンスコープは4つです。

| スコープ | 用途 |
| --- | --- |
| `commands` | スラッシュコマンドを受け取る |
| `chat:write` | 予約通知の投稿、操作結果の返信、送信済みメッセージの書き換え |
| `files:write` | `/free`の画像をアップロードし、1日後に消す |
| `im:write` | 事後予約の提案などを本人へ届けるDMチャンネルを開く |

`files:write`がなくてもボットは動き、`/free`は画像の代わりに文字だけで答えます。3.4以前から
更新した場合は、App Manifestに`files:write`を足してアプリを再インストールすると画像が出ます。

Socket Modeで動作するため、Request URLの設定は不要です。App-Level Token（`xapp-`）には
`connections:write` が必要で、これはマニフェストではなくBasic Informationから発行します。

### 3. リポジトリ実装の設定（デフォルト: Google Calendar）

Google Calendarリポジトリを使用する場合:

1. [Google Cloud Console](https://console.cloud.google.com/)でプロジェクトを作成
2. Google Calendar APIを有効化
3. サービスアカウントを作成してJSONキーをダウンロード
4. `secrets/service-account.json`として配置
5. カレンダーにサービスアカウントのメールアドレスを共有

### 4. リソース設定

`config/resources.toml`でGPUサーバーと部屋を定義:

```toml
[[servers]]
name = "gpu-server-1"

# リソースごとに通知先を設定
[[servers.notifications]]
type = "slack"  # 通知実装の選択
bot_token = "xoxb-YOUR-BOT-TOKEN"
channel_id = "C01234567..."
# オプション: 通知のタイムゾーンを設定（IANA形式）
# 指定しない場合はシステムのローカルタイムゾーンで表示されます
# timezone = "Asia/Tokyo"

# オプション: テスト用にMock通知を追加
# [[servers.notifications]]
# type = "mock"
# timezone = "America/New_York"

[[servers.devices]]
id = 0
model = "A100 80GB PCIe"
# オプション: メモリ量（GB）。メモリの合計で探すときに使う
memory_gb = 80

[[servers.devices]]
id = 1
model = "A100 80GB PCIe"
memory_gb = 80

# オプション: NVLinkで互いにつながったデバイスの組（複数書ける）
# 組の中のどの2台もつながっているものとして扱う。2台ずつなら組を分けて書く
[[servers.nvlink]]
devices = [0, 1]

[[rooms]]
name = "会議室A"
# オプション: 定員。利用人数で部屋を探すときに使う
capacity = 5

[[rooms.notifications]]
type = "slack"
bot_token = "xoxb-YOUR-BOT-TOKEN"
channel_id = "C01234567..."
# timezone = "Europe/London"

# ストレージ設定: リソース名をバックエンド固有の識別子にマップ
[storage]
type = "google_calendar"

[storage.calendars]
"gpu-server-1" = "your-calendar-id@group.calendar.google.com"
"会議室A" = "room-calendar-id@group.calendar.google.com"
```

各リソースに複数の通知実装を設定でき、異なるリソースで異なる通知先を指定できます。
`[storage]`セクションはリソース名をストレージバックエンド固有の識別子にマップします。

**GPUのメモリ量とNVLink**: `memory_gb` と `[[servers.nvlink]]` は省略できます。書くと、メモリの合計で探したり、
NVLinkでつながったGPUの中だけで探したりできます。`memory_gb` が0のとき、NVLinkの組のデバイスが2台未満のとき、
設定に無いデバイスを指しているときは、起動に失敗します。

**部屋の定員**: `capacity` は省略できます。利用人数で部屋を探すと、定員がその人数以上の部屋が候補になります。
定員を書いていない部屋はいつも候補に入ります。`capacity` が0だと起動に失敗します。

**タイムゾーン設定**: 各通知先にIANA形式のタイムゾーン名（例: `Asia/Tokyo`、
`America/New_York`、`Europe/London`）を指定できます。指定しない場合は、ボットが
動作しているシステムのローカルタイムゾーンで時刻が表示されます。タイムゾーンを
設定すると、時刻がそのタイムゾーンに変換され、タイムゾーン名と共に表示されるため、
ローカル時刻が分かりやすくなります。

### 5. 通知メッセージのカスタマイズ（オプション）

通知メッセージのテンプレートとフォーマットをカスタマイズできます:

```toml
[[servers.notifications]]
type = "slack"
bot_token = "xoxb-YOUR-BOT-TOKEN"
channel_id = "C01234567..."
timezone = "Asia/Tokyo"

# メッセージテンプレート（オプション）
[servers.notifications.templates]
created = "{user}が{resource}を{time}使います"
updated = "{user}が予約を変更: {resource} {time}"
ended_early = "{user}が予約を今で終了: {resource} {time}"
cancelled = "{user}が予約をキャンセル: {resource}"
recurring_created = "{user}が{resource}を定期予約: {recurrence} {time}"
recurring_updated = "{user}が定期予約を変更: {resource} {recurrence}"
recurring_cancelled = "{user}が定期予約をキャンセル: {resource} {recurrence}"
slot_updated = "{user}が定期予約の予約枠を変更: {resource} {time}"
slot_ended_early = "{user}が定期予約の予約枠を今で終了: {resource} {time}"
slot_cancelled = "{user}が定期予約の予約枠をキャンセル: {resource} {time}"
conflict = "{user}が既に{resource}を{time}で予約済みです"
conflict_item = "👤 {user}\n📅 {time}\n{resource_label}\n{resource}{notes}"

# フォーマット設定（オプション）
[servers.notifications.format]
resource_style = "compact"   # リソース表示スタイル
time_style = "smart"         # 時刻表示スタイル
date_format = "md"           # 日付フォーマット
```

通知は予約（単発予約・定期予約）を単位とし、どのテンプレートを使うかは次のとおりです。

| テンプレート | 使われるとき |
| --- | --- |
| `created`/`updated`/`cancelled` | 単発予約が作られた・変更された・キャンセルされた |
| `ended_early` | 単発予約を今で終了した。未設定なら、`updated`を設定していればそれを、していなければ既定を使う |
| `recurring_created`/`recurring_updated`/`recurring_cancelled` | 定期予約が作られた・複数の予約枠に及んで変更された・キャンセルされた |
| `slot_updated`/`slot_cancelled` | 定期予約の予約枠が1つだけ変更された・キャンセルされた |
| `slot_ended_early` | 定期予約の予約枠を1つ今で終了した。未設定なら、`slot_updated`を設定していればそれを、していなければ既定を使う |

定期予約は予約枠の数だけ通知されることはなく、1件にまとめて通知されます。
定期予約のテンプレートでは`{recurrence}`（「毎週 月・水」などの繰り返しの規則）も使えます。
このとき`{time}`は初回の予約枠の期間です。以前の設定キー`deleted`は`cancelled`として読み込まれます。

`conflict`は予約リクエストが競合により拒否された際に使われます。
**単一の競合**の場合のみこのテンプレートが使われます。
`created`/`updated`/`cancelled`とは異なり、プレースホルダーは拒否された
リクエストではなく、競合の原因となった**既存の**予約枠を指します。
`{user}`はその予約者、`{time}`はその期間、`{resource}`は競合した
リソースそのものです。予約を試みたユーザー本人にのみ表示され、
競合したリソースに設定された通知設定（テンプレート・フォーマット）が
使われます（リソース全体への通知配信ではありません）。

`conflict_item`は**複数の競合が発生した場合**に、各競合をリスト表示する際に
使われます。`conflict`と異なり、見出しを含まない簡潔な形式です。
複数競合時は最初に「N件の予約と重複しています。」という件数行が
ビルダー側で自動的に付加され、その後、各競合に対して`conflict_item`
テンプレートを適用した項目が表示されます。件数行はテンプレートで
カスタマイズできません。`conflict_item`を定義しない場合は、以下の
デフォルト形式で表示されます。

1回の予約リクエストで複数リソース（例: サーバー全体）を指定し、
そのうち複数件が（場合によっては異なる既存予約と）競合した場合は、
複数の競合がある場合は件数行 + `conflict_item` リスト、
単一の競合の場合は `conflict` テンプレートで表示されるため、
一部の競合が黙って握りつぶされることはありません。

**プレースホルダー:**

| プレースホルダー | 説明 |
| --- | --- |
| `{user}` | ユーザー名/Slackメンション |
| `{resource}` | リソース情報 |
| `{time}` | 期間 |
| `{notes}` | 備考セクション（`\n\n📝 備考\n...`形式で展開、なければ空文字） |
| `{resource_label}` | リソースラベル（例: 💻 予約GPU） |

**resource_style オプション:**

| 値 | 出力例 |
| --- | --- |
| `full`（デフォルト） | gpu-server-1 / A100 80GB PCIe / GPU:0 |
| `compact` | gpu-server-1 0,1,2 |
| `server_only` | gpu-server-1 |

**time_style オプション:**

| 値 | 出力例 |
| --- | --- |
| `full`（デフォルト） | 2024-01-15 19:00 - 2024-01-15 21:00 (Asia/Tokyo) |
| `smart` | 1/15 19:00-21:00（同日なら終了日省略） |
| `relative` | 今日 19:00-21:00、明日 10:00-12:00 |

**date_format オプション:**

| 値 | 出力例 |
| --- | --- |
| `ymd`（デフォルト） | 2024-01-15 |
| `md` | 1/15 |
| `md_japanese` | 1月15日 |

### 6. GPU実利用状況監視アダプタの設定（オプション・実験的機能）

実際のGPU利用状況を予約と突き合わせる機能（未予約利用の検知等）の監視部分は、
`ResourceUsageObserver`ポートの実装を差し替えることで研究室のインフラに合わせられます。
現時点で提供している実装は以下の2つです。

| 実装 | 用途 |
| --- | --- |
| Mock | テスト・開発用（常に空の結果を返す） |
| `SharedFileResourceUsageObserver` | 共有ファイルシステム経由で各サーバーのGPU利用状況を読み取る |

`SharedFileResourceUsageObserver`を使う場合、各GPUサーバー側で`gpu-usage-reporter`バイナリを
cron登録する必要があります。このバイナリはリリースアーカイブ
（`lab-resource-manager-x86_64-unknown-linux-musl.tar.gz`等）に`lab-resource-manager`本体と
一緒に同梱されています。

**前提条件:**

- 監視対象の全サーバーから読み書きできる共有ディレクトリ（NFS等）
- 各サーバーに`nvidia-smi`・`getconf`・`getent`（いずれも標準的なLinux環境に含まれる）があること。
  `gpu-usage-reporter`自体はmuslスタティックビルドのため、これ以外の実行時依存はない

**セットアップ手順:**

このバイナリは「送り出す側」の設定です。LRM本体が動くサーバー自身も含め、
**監視対象の全サーバーに個別にデプロイ**し、
各サーバー自身の`--server-name`を指定してcron登録してください。

1. `gpu-usage-reporter`を監視対象の全サーバーに配置する
2. 各サーバーのcrontabに、そのサーバー自身の名前で登録する（1分間隔の例）:

   ```cron
   # gpu-server-1側のcrontab
   * * * * * /usr/local/bin/gpu-usage-reporter \
       --server-name gpu-server-1 --output-dir /mnt/shared/lrm-gpu-status

   # gpu-server-2側のcrontab
   * * * * * /usr/local/bin/gpu-usage-reporter \
       --server-name gpu-server-2 --output-dir /mnt/shared/lrm-gpu-status
   ```

   `--output-dir`はどのサーバーからも同じ共有ディレクトリを指す必要があります（前提条件参照）。
   `--server-name`には`config/resources.toml`の`servers[].name`と一致する値を、
   **そのサーバー自身の名前で**指定してください（他サーバーの名前を指定すると誤ったサーバーの
   レポートとして上書きされます）。

3. 出力される`{server名を小文字化}.json`のスキーマ:

```json
{
  "server": "gpu-server-1",
  "generated_at": "2026-07-24T12:00:00+00:00",
  "processes": [
    {
      "device_number": 0,
      "os_user": "alice",
      "started_at": "2026-07-24T10:00:00+00:00",
      "used_memory_mib": 38000
    }
  ],
  "unattributed": [
    {
      "device_number": 1,
      "uid": 100000,
      "started_at": "2026-07-24T11:00:00+00:00",
      "used_memory_mib": 24000
    }
  ],
  "devices": [
    {"device_number": 0, "peak_utilization_percent": 87}
  ]
}
```

`unattributed`は、実UIDをこのホストのユーザー名に解決できなかったプロセスです
（コンテナ内のUID、user namespaceでずらされたUID等）。持ち主は分かりませんが、
そのGPUが使われていることの証拠として数えられます。この欄を書かない古い
`gpu-usage-reporter`のレポートも読み続けられます。

`generated_at`から一定時間（既定5分想定）経過したファイルは古いデータとみなされ無視されます。
cronが停止した場合に古い利用状況を「今も使用中」と誤判定しないための仕組みです。

`devices`は、GPUがその実行のあいだにどれだけ計算していたかです。`gpu-usage-reporter`は
`--sample-seconds`（既定30秒）のあいだ毎秒稼働率を読み、その**最大値**を報告します。
`nvidia-smi`が返す稼働率はごく短い期間の瞬間値であり、一度読むだけでは途切れがちな計算を
取りこぼすためです。実行間隔より短い値を指定してください（1分間隔なら30秒程度）。長くするほど
取りこぼしは減ります。この窓のぶんだけ1回の実行時間が延びます。

`processes[].used_memory_mib`は、その利用者がそのデバイスで確保しているメモリ量です。
デバイス全体の使用量ではなく利用者ごとの合計なので、他人のプロセスの分は混ざりません。

稼働率を読み出せない環境（`utilization.gpu`が`[N/A]`を返すGPU、`devices`を書かない旧版の
`gpu-usage-reporter`）では、この欄は空になります。空であることは「計算していない」ではなく
「計算していたかを問えない」として扱われ、そのGPUの判定は従来どおりプロセスの有無だけで
行われます。`used_memory_mib`が欠けている場合も同様に、確保量を伝えないだけで判定は行われます。

**LRM本体側での機能有効化:** 実利用と予約の突合処理（未予約利用の事後予約提案をSlack DMで送る、
無断使用を通知する）はデフォルトでは無効です。上記の`gpu-usage-reporter`と同じ共有ディレクトリを
`GPU_USAGE_REPORTS_DIR`に指定すると有効になります。

| 環境変数 | デフォルト値 | 用途 |
| --- | --- | --- |
| `GPU_USAGE_REPORTS_DIR` | (未設定=機能無効) | `SharedFileResourceUsageObserver`が読み取る共有ディレクトリ |
| `GPU_USAGE_MAX_STALENESS_SECS` | `300` | レポートを無視し始める経過時間（秒） |
| `UNRESERVED_USAGE_THRESHOLD_SECS` | `600` | 未予約利用を提案対象とみなす継続時間の閾値（秒） |
| `IDLE_RESERVATION_THRESHOLD_SECS` | `1800` | 利用をひとつも観測できない予約を知らせるまでの時間（秒）。残り時間がこれに満たない予約には知らせない |
| `IDLE_HELD_GPU_THRESHOLD_SECS` | `3600` | GPUを押さえたまま計算が走らない予約を知らせるまでの時間（秒） |
| `COMPUTING_GPU_UTILIZATION_PERCENT` | `5` | 計算が走っているとみなす稼働率（%）。`0`にすると押さえたまま計算していない予約の検知が実質的に止まる |
| `IDLE_HELD_GPU_NOTICES` | `observe` | 押さえたまま計算していない予約を、`notify`（予約者に知らせる）か`observe`（ログに数えるだけ）か |
| `IDLE_NOTICE_SILENCE_SECS` | `14400` | 一度声をかけてから、次に声をかけるまで置く時間（秒） |
| `RESERVATION_PROPOSAL_DURATION_CANDIDATES_HOURS` | （未設定） | Slack DMで提示する利用時間候補（時間、カンマ区切り）。未設定なら、本人（足りなければ研究室全体）の過去90日の予約の長さから作る。作れなければ `1,2,3,5,8` |

**押さえたまま計算していない予約について**: プロセスが乗っていることは、計算が走っていることを
意味しません。メモリだけを確保して待機させる使い方（常駐させた推論サーバー、開いたままの
ノートブック、止まった学習ジョブ）では、GPUは他の人が使えないまま何も進んでいません。
プロセスが乗っているGPUで`COMPUTING_GPU_UTILIZATION_PERCENT`以上の稼働率が
`IDLE_HELD_GPU_THRESHOLD_SECS`のあいだ一度も出なければ、予約者へDMを送ります。

判定は誰のプロセスかを問いません。Docker等のコンテナ実行ではプロセスの名義を予約者に
辿れませんが、予約が押さえているデバイスの上で計算が走っていれば使われている、確保だけが
残っていれば押さえたまま、と読みます。このため予約者のOSユーザー名の紐付け（`/link-user`）は
この判定の前提ではありません。名義の照合は無断使用の検知だけが行います。

判定はGPU1台ずつ行います。8枚のうち1枚で計算が走っていることは、残りの7枚が使われている
ことを意味しません。一部だけが休んでいる場合は、どのGPUのことなのかを添えて知らせます。

この猶予はプロセスが立っていない場合（`IDLE_RESERVATION_THRESHOLD_SECS`）より長く取っています。
待機させること自体に意味がある使い方は立ち上げ直しに時間がかかり、同じ物差しで急かすと
手を止めさせてしまうためです。DMは終了を強いるものではなく、「今で終了する / まだ使う /
予約をキャンセルする」の3択を尋ねるものです。

「まだ使う」を選ぶと`IDLE_NOTICE_SILENCE_SECS`のあいだ黙ります。無期限ではありません。
「まだ使う」は使うつもりだという申告であって、その予約が終わるまで何をしても構わないという
意味ではないためです。実際に計算が走り始めた時点でも記録は解かれ、次に手が止まったときは
改めて数え直します。

**まず様子を見る**: `IDLE_HELD_GPU_NOTICES`の既定は`observe`で、この見分け方によるDMは
送られません。閾値が研究室の実態に合っているかを確かめる前に人を急かさないためです。
1分ごとのログに`held`（押さえている全部が休んでいる）・`held_partially`（一部が休んでいる）・
`withheld`（知らせる頃合いだったが送らなかった）が出ます。しばらく眺めて納得できたら
`IDLE_HELD_GPU_NOTICES=notify`に切り替えてください。プロセスが1つもない場合の通知
（1.7からある挙動）はこの設定に関わらず送られます。

有効化すると、OSアカウントが紐付け済み（`/link-user`）かつSlackアカウントも紐付け済みの利用者に、
利用時間候補ごとのボタン付きDMが送られます。ボタンを押すと、実際に利用が始まった時刻から
遡って予約が作成されます。

他人の既存予約と競合する利用（予約者と異なる人物がリソースを使用している）を検知した場合は、
リソースの通知チャンネルへブロードキャストするのではなく、**実際に利用している本人へ直接DM**を
送り、利用の停止または自分自身での予約を促します。このDMは、実際の利用者のOSアカウントが
Slackアカウントも紐付いたメールアドレスにリンクされている場合にのみ送信できます。サーバー上で
観測されたOSアカウントが誰にもリンクされていない場合、それが無断使用かどうか原理的に判定
できないため通知自体をスキップします。この検知機能を機能させるには、サーバー利用者全員を
`/link-user`で紐付けておく必要があります。

**現時点での制限**: この配線はモックアダプタを使ったユニット/統合テストで検証済みで、
`gpu-usage-reporter`は実GPUサーバー（NVIDIAドライバ580系）で動作を確認しています。
実際のSlack DM送信（`conversations.open`/`chat.postMessage`）は実運用環境ではまだ
行われていません。Slack DMの送信にはSlackアプリに`im:write`・`chat:write`スコープが必要です。

**DMが届くことを、人を巻き込まずに確かめる**: 管理者自身の予約1つで一巡させられます。

1. 自分のSlackアカウントとメールアドレスが紐付いていること（`/register-calendar`）を確かめる
2. 自分名義でGPUを1枚、2時間ほど予約する（他の人が使っていないもの）
3. `IDLE_RESERVATION_THRESHOLD_SECS=60`・`IDLE_HELD_GPU_THRESHOLD_SECS=60`・
   `IDLE_HELD_GPU_NOTICES=notify`で起動する
4. そのGPUに何もプロセスを置かないまま数分待つ → プロセス不在のDMが届く
5. 「✅ まだ使う」を押したうえで、そのGPUでメモリだけを確保するプロセスを立てる
   （例: `python -c "import torch; torch.zeros(1, device='cuda:0'); input()"`）
6. `IDLE_NOTICE_SILENCE_SECS`の経過後、押さえたまま計算していないDMが届く

確認できたら閾値を戻し、`IDLE_HELD_GPU_NOTICES`を`observe`に戻して様子を見る運用に入って
ください。手順3で閾値を短くしている間は、他の人の予約にもDMが飛ぶ点に注意してください。

### 7. MCPサーバーの設定（オプション）

Claude Codeなどのエージェントから、LRM本体プロセス内に組み込まれたMCP（Model Context
Protocol）サーバー経由で予約の閲覧・作成・変更・今で終了・キャンセルができます。新しいバイナリや
systemdサービスは不要で、既存の`lab-resource-manager`プロセス内にHTTP/SSEリスナーが
追加のタスクとして起動します。Googleサービスアカウントキーは引き続きLRM本体のホスト
1箇所にしか存在しません。

**前提**: 研究室のサーバー群とメンバーの端末が同一LAN内で相互に通信できること。インターネット
への公開は範囲外です。

**環境変数:**

| 環境変数 | デフォルト値 | 用途 |
| --- | --- | --- |
| `MCP_LISTEN_ADDR` | (未設定=機能無効) | MCPサーバーのHTTP/SSEリッスンアドレス（例: `0.0.0.0:8787`） |
| `MCP_TOKENS_FILE` | `/var/lib/lab-resource-manager/mcp_tokens.json` | MCPアクセストークンの永続化ファイル |
| `MCP_ALLOWED_HOSTS` | (必須。`MCP_LISTEN_ADDR`設定時に未設定だと起動失敗) | リクエストで許可する`Host`ヘッダの値（カンマ区切り、例: `<LRM本体のホスト>:8787,192.168.1.10:8787`） |
| `MCP_TLS_CERT_FILE` | (未設定=TLS無効) | MCPサーバーのTLS証明書ファイルパス（PEM形式）。`MCP_TLS_KEY_FILE`とセットで指定 |
| `MCP_TLS_KEY_FILE` | (未設定=TLS無効) | MCPサーバーのTLS秘密鍵ファイルパス（PEM形式）。`MCP_TLS_CERT_FILE`とセットで指定 |

`MCP_ALLOWED_HOSTS`は、LRM本体が実際に到達可能なホスト名/IPとポートの組み合わせを、
メンバーがクライアント設定で使う値と一致させて指定してください。`MCP_LISTEN_ADDR`を設定して
MCP機能を有効化する場合、`MCP_ALLOWED_HOSTS`の指定は必須です（未設定だと起動時にエラーで
終了します。設定し忘れたまま検証なしで動いてしまうことを防ぐためのfail-closedな挙動です）。

`MCP_TLS_CERT_FILE`/`MCP_TLS_KEY_FILE`は片方だけ設定すると起動時エラーになります。TLSは
推奨ですが必須ではありません。両方とも未設定ならHTTPで起動し、Bearerトークンが平文で
送信される旨の警告ログを出します。

**TLSの設定（推奨）:**

Bearerトークンを平文でLAN上に流さないため、TLS化を強く推奨します。自己署名の内部CAを
1回だけ作成し、そこから発行したサーバー証明書をLRM本体に設定します:

```bash
# 1. 内部CAを作成（1回限り）
openssl req -x509 -newkey rsa:4096 -keyout ca.key -out ca.crt -days 3650 -nodes \
  -subj "/CN=lab-resource-manager internal CA"

# 2. LRM本体用のサーバー証明書をそのCAで署名して発行
#    （SANに実際のホスト名/IPを含めること）
openssl req -newkey rsa:2048 -keyout mcp.key -out mcp.csr -nodes -subj "/CN=<LRM本体のホスト>"
openssl x509 -req -in mcp.csr -CA ca.crt -CAkey ca.key -CAcreateserial \
  -out mcp.crt -days 825 \
  -extfile <(echo "subjectAltName=DNS:<LRM本体のホスト>,IP:<LRM本体のIP>")
```

```bash
MCP_TLS_CERT_FILE=/etc/lab-resource-manager/mcp.crt
MCP_TLS_KEY_FILE=/etc/lab-resource-manager/mcp.key
```

**クライアント側の信頼設定**: 証明書の信頼はMCPクライアントのアプリ単位の設定ではなく、
**OSの証明書ストア単位**で設定できるため、`ca.crt`を各メンバーの端末に配って回る必要は
ありません。メンバーが共有マシン（例: 各自がSSHでログインして使う共有GPUサーバー）上で
Claude Codeなどのエージェントセッションを動かす運用であれば、そのマシンのシステム証明書
ストアに`ca.crt`を1回登録するだけで、そこで動く全プロセス（MCPクライアントがどんな内部
HTTPライブラリを使っていても）が自動的に証明書を信頼するようになります:

```bash
# エージェントセッションが動く共有マシンそれぞれで実行（Debian/Ubuntu系の例）
sudo cp ca.crt /usr/local/share/ca-certificates/lab-resource-manager.crt
sudo update-ca-certificates
```

CA証明書を信頼させること自体は受動的な設定で、誰にも新しいアクセス権を与えません（実際の
認可は引き続きBearerトークンが担います）。将来、メンバーが個人のノートPC等からも接続したく
なった場合は、その端末にも同じ`ca.crt`を追加してください。

**認証: `/mcp-token`コマンド**

メンバーはSlackで以下を実行し、自分専用のアクセストークンを取得します:

```text
/mcp-token
```

呼び出した本人のメールアドレス（`/link-user`または`/register-calendar`で紐付け済みである
必要があります）宛に、本人にのみ見えるエフェメラルメッセージでトークンが表示されます。
再実行すると新しいトークンが発行され、古いトークンは自動的に失効します（1人1トークン）。

**メンバー側の設定例（`.mcp.json`）:**

```json
{
  "mcpServers": {
    "lab-resource-manager": {
      "url": "https://<LRM本体のホスト>:8787/mcp",
      "headers": {
        "Authorization": "Bearer <発行されたトークン>"
      }
    }
  }
}
```

（TLS未設定の場合は`https://`の代わりに`http://`を使ってください。）

**提供ツール:**

| ツール名 | 内容 |
| --- | --- |
| `list_resources` | 予約できるリソース（GPUサーバーとデバイス、部屋）を一覧表示 |
| `find_candidates` | 条件に合う予約の候補を、サーバー（部屋）ごとにいちばん早い開始で探す。GPU は台数か VRAM の合計・サーバー・NVLink（prefer／require）、部屋は名前か利用人数で。譲渡可の予約から譲ってもらう時間も返す |
| `check_availability` | 指定期間における各リソースの空きを調べる（最長60日、サーバー・部屋で絞り込み可） |
| `list_reserved_slots` | 今後60日に重なる（進行中を含む）すべての予約枠を一覧表示 |
| `list_my_reserved_slots` | 今後60日に重なる自分の予約枠を一覧表示 |
| `get_reserved_slot` | 予約枠IDを指定して予約枠の詳細を取得 |
| `get_reservation` | 予約IDを指定して予約の詳細を取得（定期予約なら繰り返しの規則も） |
| `create_reservation` | 単発予約を作る（GPUサーバーまたは部屋）。`sharing` で、他の人が同じリソースを同じ時間に予約してよいかを決める: `exclusive`（既定、占有）、`shared`（`shared` どうしなら重なってよい）、`yieldable`（誰でも重ねて予約でき、重なった時間を譲る。元の予約者には Slack の DM で知らせる） |
| `update_reserved_slot` | 自分の予約枠の時間・備考を変更 |
| `end_reserved_slot_early` | 進行中の自分の予約枠を今の時点で終了し、残り時間を解放 |
| `cancel_reserved_slot` | 自分の予約枠を1つキャンセルする（定期予約の他の予約枠は残る） |
| `cancel_reservation` | 自分の予約を丸ごとキャンセルする（定期予約ならすべての予約枠） |

書き込み系ツールは、呼び出し元のBearerトークンに紐づくメールアドレスを予約者として扱います。
他人の予約の変更・キャンセルは、`/reserve`と同じ認可ルール（予約者本人のみ）により拒否されます。

TLSの動作自体（自己署名証明書でのハンドシェイク成立、CA未信頼時の拒否、認証ミドルウェアが
TLS層とは独立してBearerトークンを要求すること）は開発環境で確認済みです。

**現時点での制限**: LAN内の別端末からのHTTP/SSE接続確認、`/mcp-token`の実Slack動作確認、
およびClaude Code等の実際のMCPクライアントが共有マシンに登録したCA証明書を実際に
信頼して接続できることの確認は、開発環境のDockerサンドボックスでは実行できないため
未検証です。

## システムの起動

### サービス管理

```bash
# サービスを起動
sudo systemctl start lab-resource-manager

# サービスを停止
sudo systemctl stop lab-resource-manager

# ステータスを確認
sudo systemctl status lab-resource-manager

# ログを確認
sudo journalctl -u lab-resource-manager -f

# 自動起動を有効化
sudo systemctl enable lab-resource-manager
```

### 管理者用コマンド

管理者は、他の人物の識別情報をメールアドレスに紐付けできます:

```text
/link-user
```

モーダルが開き、ラジオボタンで紐付け対象を切り替えられます:

- **Slackユーザー**: Slackユーザーを選択し、メールアドレスを入力します。従来どおりGoogle
  Calendarへのアクセス権を付与します。
- **OSユーザー名**: GPUサーバーを選択し、その人物のOSユーザー名とメールアドレスを入力します。
  これにより、上記の未予約利用の事後予約提案・無断使用DM機能が「実際に誰がプロセスを実行して
  いるか」を特定できるようになります。これを行わないと、観測されたOSユーザー名は誰にも
  解決できません。

### 監視の稼働確認

実利用の監視がいま効いているかは、Slackから確認できます:

```text
/lrm-status
```

動いているlab-resource-managerのバージョンと起動からの経過時間、サーバーごとのレポートの
届き具合が、本人にのみ見えるメッセージで返ります。

```text
🤖 lab-resource-manager 1.7.0 ・ 起動から3日4時間

🔍 実利用の監視
✅ `Thalys` 1分前のレポート
⚠️ `Freccia` 42分前のレポートで止まっています
❌ `Alfa` レポートが届いていません（gpu-usage-reporter の実行を確認してください）

突合は1分ごと。5分より古いレポートは使いません。30分使われていない予約と、1時間計算が走らないGPUは予約者に知らせます。
```

印の意味は次のとおりです。

| 印 | 状態 | 見るべきところ |
| --- | --- | --- |
| ✅ | 利用状況を把握できている | — |
| ⚠️ | レポートは届いているが古い | そのサーバーの`gpu-usage-reporter`が滞っていないか |
| ❌ | レポートが届かない、または読めない | cronの設定、共有ディレクトリへの書き込み権限 |

監視が止まっていても、未予約利用の提案と未使用予約のお知らせが黙るだけで、誰にも通知は
届きません。定期的に確認してください。

その下には、Slack からの操作にどれくらいで応答できているかが、操作の種類（スラッシュコマンド名、
ボタンの`action_id`、モーダルの`callback_id`）ごとに出ます。直近1時間と起動からの、中央値・
99%の値・最大です。時間は操作を受け取ってから処理を終えるまでで、途中で行う Slack や Google
カレンダーとの通信を含みます。分位点は度数分布から読むため、最大で約19%大きく出ることがあります。
記録はメモリに持つため、ボットを起動し直すと最初からになります。

```text
⏱️ 応答時間（操作を受け取ってから処理を終えるまで。Slack・Google カレンダーとの通信を含む）

• `/free`　直近1時間: 12回 中央値 40ms・99% 95ms・最大 95ms ／ 起動から: 80回 中央値 38ms・99% 120ms・最大 140ms
• `free_show_day`　直近1時間: 3回 中央値 610ms・99% 840ms・最大 840ms ／ 起動から: 20回 中央値 580ms・99% 1.2s・最大 1.2s
```

このコマンドを使うには、Slackアプリの設定画面でスラッシュコマンド`/lrm-status`を登録する必要が
あります（[api.slack.com/apps](https://api.slack.com/apps) → 対象アプリ → Slash Commands）。

### ログ

ログは構造化されたレコードとしてjournaldへ出力されます。レベルは`RUST_LOG`で制御します。

```bash
# ログを追う
sudo journalctl -u lab-resource-manager -f

# 整形済みの行ではなくフィールドとして読む
sudo journalctl -u lab-resource-manager -o json | jq 'select(.MESSAGE | contains("reservation created"))'
```

各ポーリングの終わりに1行の要約が出ます。異常に気づく手段としてはこれが最も速いです。

```text
reconcile pass finished
  observed=6 reserved_slots_in_progress=5 matched_to_a_reserved_slot=5
  unreserved_sessions=1 failures=0 elapsed_ms=412
change detection pass finished
  reservations=23 appeared=0 disappeared=0 notifications=0 elapsed_ms=380
```

件数が跳ねたり`elapsed_ms`が伸びていれば、目に見える形で壊れる前に問題を捉えられます。
`appeared`/`disappeared`は予約枠の増減、`notifications`は実際に送った通知の数です。
定期予約は予約枠の増減を1件にまとめて伝えるため、`notifications`は増減の数より少なくなりえます。

`RUST_LOG=debug`にすると、各処理の詳細（フォームの解析、モーダルの操作、個別のSlack API呼び出し）も出ます。
量が多いため、特定の問題を調べるときに使うもので、通常運用向けではありません。

**ログに含まれる個人情報**: ログには予約者のメールアドレスとOSユーザー名が含まれます。これは意図的なもので、
誰が予約し、誰がキャンセルしたかを後から答えられるようにするためです。閲覧できるのはjournaldを読める範囲
（`adm`および`systemd-journal`グループ）に限られます。外部のログ収集サービスへ転送する場合は、
この個人情報がホストの外へ出ることになるため、許容できるかを先に判断してください。

**問い合わせのあったメッセージを辿る**: このサービスが投稿したメッセージは、Slackが割り当てた
`channel`と`ts`とともに記録されます。この2つの組がメッセージの識別子です。
`.../archives/<channel>/p<数字>`という形のパーマリンクが手元にあれば、末尾6桁の前に小数点を
入れたものが`ts`になります。

```bash
# 教えてもらったメッセージに対応するログ行を探す
sudo journalctl -u lab-resource-manager | grep 'ts=1785207600.123456'
```

同じ行に予約IDと送信先も入っているため、「この通知はおかしい」という報告から、
元になった予約まで辿れます。例外はエフェメラルメッセージ（スラッシュコマンドやボタンへの
非公開の返信）です。Slackが識別子を返さないため、この方法では特定できません。

## インストール

[GitHub Releases](https://github.com/kano-lab/lab-resource-manager/releases)から最新版をダウンロードして実行:

```bash
# 展開してインストール
tar -xzf lab-resource-manager-x86_64-unknown-linux-gnu.tar.gz
sudo bash deploy/install.sh
```

インストールされるもの:

- `/usr/local/bin/lab-resource-manager` - メインバイナリ
- `/etc/lab-resource-manager/` - 設定ディレクトリ
- `/var/lib/lab-resource-manager/` - データディレクトリ
- `/etc/systemd/system/lab-resource-manager.service` - systemdサービス

Dockerデプロイからアップグレードする場合は、[マイグレーションガイド](MIGRATION_ja.md)を参照してください。

### マイナー・パッチ版の自動適用（オプション）

`deploy/auto-update.sh` を systemd timer で毎晩動かすと、インストール済みと同じメジャー版の
新しいリリースが出ていれば自動で入れ替えます。メジャー版は破壊的変更を含むため自動では適用せず、
ログに「新しいメジャー版がある」とだけ残します。

```bash
sudo install -m 755 deploy/auto-update.sh /usr/local/sbin/lab-resource-manager-auto-update
sudo cp deploy/lab-resource-manager-update.service deploy/lab-resource-manager-update.timer /etc/systemd/system/
# いま動いている版を書いておく（バイナリは環境変数なしでは --version を返さないため）
sudo mkdir -p /var/lib/lab-resource-manager-updater
echo 3.0.0 | sudo tee /var/lib/lab-resource-manager-updater/installed-version
sudo systemctl daemon-reload
sudo systemctl enable --now lab-resource-manager-update.timer
```

入れ替える前に次を確かめ、どれかが満たされなければ何も変えずに失敗します。

- draft でも pre-release でもないリリースであること
- ダウンロードしたアーカイブの sha256 が、GitHub がそのアセットについて返す digest と一致すること
- アーカイブ内の `deploy/lab-resource-manager.service` がインストール済みのものと同一であること（unit が変わる版は `install.sh` で手で入れる）

入れ替えて再起動したあと、サービスが active のまま同じ PID で 60 秒動き続けなければ、元のバイナリに戻して
再起動し、`lab-resource-manager-update.service` を失敗として終わります。直前のバイナリは
`/usr/local/bin/lab-resource-manager.prev` に残ります。

既定では `x86_64-unknown-linux-musl` のアーカイブを使います。gnu 版を使う場合は、unit の `[Service]` に
`Environment=LRM_UPDATE_TARGET=x86_64-unknown-linux-gnu` を足してください。

```bash
# 結果の確認
systemctl list-timers lab-resource-manager-update.timer
sudo journalctl -u lab-resource-manager-update.service
# いますぐ確認したいとき
sudo systemctl start lab-resource-manager-update.service
```

メジャー版を手で入れたときは、`installed-version` もその版に書き換えてください。書き換えないと、
古いメジャー版の新しいリリースを探し続けます。
