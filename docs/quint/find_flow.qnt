// 予約の流れ（/reserve から結果まで）を、1人の利用者と2台の GPU、1つの時間帯に絞って表す状態機械。
//
// FIXED = false は以前のフォーム: 利用者がリソースと時間を決めて送り、送った後で重なりを知る。
// FIXED = true は「空きを探す」の流れ（#231〜#234）: 空いている（または譲渡可の予約と重なる）候補だけを並べ、
// 確認画面を送ったら「予約しています」を出し、結果か代わりの候補に書き換える。
// 同じ約束（不変条件）を両方に当てて比べる。
//
// 写し（メモリ上の一覧）はカレンダーより遅れる。LRM を通した書き込みのあとは裏で読み直され
// （refresh_on_write）、カレンダーを直接編集したときは次に読み直すまで（5分以内）古いまま。
// どちらも「写しを読み直す」までは古いので、モデルでは区別しない。
//
// 検査:
//   quint run    find_flow.qnt --main=improved --invariant=allPromises --max-steps=12 --max-samples=20000
//   quint verify find_flow.qnt --main=improved --invariant=allPromises --max-steps=10
//   quint run    find_flow.qnt --main=previous --invariant=allPromises   （反例が見つかる）
module find_flow {
  const FIXED: bool

  type Gpu = int
  val GPUS: Set[Gpu] = Set(0, 1)

  // 時間帯の中で GPU を押さえている人
  type Holder = Nobody | Me | Other | OtherYieldable

  type Screen =
    | Closed        // 何も開いていない
    | Form          // 以前のフォーム（FIXED = false）
    | Find          // 空きを探す
    | Confirm       // 予約の確認
    | Pending       // 予約しています
    | Result        // 予約の結果（予約の詳細つき）
    | Alternatives  // 代わりの候補
    | Message       // 以前の、結果を伝えるだけのメッセージ

  type Outcome = NoOutcome | Reserved | Refused

  var screen: Screen
  var actual: Gpu -> Holder     // カレンダーの本当の状態
  var view: Gpu -> Holder       // 写し（候補を探すときに見る）
  var shown: Set[Gpu]           // 並べている候補
  var viewWhenShown: Gpu -> Holder // 候補を並べたときの写し
  var chosen: Gpu               // 確認画面で選んでいる候補
  var bookedSinceShown: bool    // 候補を見せたあとに他の人が予約したか
  var copyWasStale: bool        // 候補を見せたときの写しが、カレンダーに追いついていなかったか
  var outcome: Outcome          // 直前の送信の結果
  var results: int              // 直前の送信について届いた結果の数
  var resultHasDetails: bool    // 届いた結果に予約の詳細があるか
  var yielded: int              // 譲渡可の予約が時間を譲った回数
  var yieldNotices: int         // 元の予約者への知らせの数
  var buttonsOnMine: bool       // 自分の予約の通知に押せるボタンが付いているか

  // 写しで空いている（または譲渡可の予約と重なる）GPU
  def availableIn(m: Gpu -> Holder): Set[Gpu] =
    GPUS.filter(g => m.get(g) == Nobody or m.get(g) == OtherYieldable)

  def mine(m: Gpu -> Holder): bool = GPUS.exists(g => m.get(g) == Me)

  action init = all {
    nondet start = GPUS.setOfMaps(Set(Nobody, Other, OtherYieldable)).oneOf()
    all {
      actual' = start,
      view' = start,
      viewWhenShown' = start,
    },
    screen' = Closed,
    shown' = Set(),
    chosen' = 0,
    bookedSinceShown' = false,
    copyWasStale' = false,
    outcome' = NoOutcome,
    results' = 0,
    resultHasDetails' = false,
    yielded' = 0,
    yieldNotices' = 0,
    buttonsOnMine' = false,
  }

  action keepCounters = all {
    yielded' = yielded,
    yieldNotices' = yieldNotices,
    buttonsOnMine' = buttonsOnMine,
  }

  // /reserve（または /free の予約ボタン）
  action open = all {
    screen == Closed,
    if (FIXED) all { screen' = Find, shown' = availableIn(view) }
    else all { screen' = Form, shown' = GPUS }, viewWhenShown' = view,  // 以前のフォームは空きを見せず、どれでも選べる
    bookedSinceShown' = false,
    copyWasStale' = (view != actual),
    outcome' = NoOutcome, results' = 0, resultHasDetails' = false,
    actual' = actual, view' = view, chosen' = chosen, keepCounters,
  }

  // 条件を変える（候補を並べ直す）
  action research = all {
    FIXED,
    screen == Find or screen == Alternatives,
    screen' = screen,
    shown' = availableIn(view), viewWhenShown' = view,
    bookedSinceShown' = false,
    copyWasStale' = (view != actual),
    actual' = actual, view' = view, chosen' = chosen,
    // 候補を出し直したら、前の送信は終わったものとする
    outcome' = NoOutcome, results' = 0, resultHasDetails' = false, keepCounters,
  }

  // 候補の予約ボタン（以前はフォームで GPU を選ぶ）
  action pick = all {
    screen == Find or screen == Alternatives or screen == Form,
    nondet g = shown.oneOf()
    all {
      chosen' = g,
      screen' = if (screen == Form) Form else Confirm,
    },
    shown' = shown, viewWhenShown' = viewWhenShown, actual' = actual, view' = view,
    bookedSinceShown' = bookedSinceShown, copyWasStale' = copyWasStale,
    outcome' = outcome, results' = results, resultHasDetails' = resultHasDetails, keepCounters,
  }

  // 送る。新しい流れは「予約しています」を出して、終わったら書き換える
  action submit = all {
    (FIXED and screen == Confirm) or (not(FIXED) and screen == Form and shown.contains(chosen)),
    if (FIXED) all {
      screen' = Pending,
      actual' = actual, view' = view, outcome' = NoOutcome, results' = 0,
      resultHasDetails' = false, keepCounters,
    } else finish,
    shown' = shown, viewWhenShown' = viewWhenShown, chosen' = chosen,
    bookedSinceShown' = bookedSinceShown, copyWasStale' = copyWasStale,
  }

  // 予約を作った結果を出す（新しい流れは Pending のあと）
  action complete = all {
    FIXED,
    screen == Pending,
    finish,
    shown' = if (actual.get(chosen) == Other) availableIn(view).exclude(Set(chosen)) else shown, viewWhenShown' = view,
    chosen' = chosen,
    bookedSinceShown' = bookedSinceShown, copyWasStale' = copyWasStale,
  }

  // カレンダーに書く。重なりの判定はいつもカレンダーで行う
  action finish = {
    val holder = actual.get(chosen)
    if (holder == Other) all {
      outcome' = Refused,
      results' = results + 1,
      resultHasDetails' = false,
      screen' = if (FIXED) Alternatives else Message,
      actual' = actual, view' = view, keepCounters,
    } else all {
      outcome' = Reserved,
      results' = results + 1,
      resultHasDetails' = true,
      screen' = if (FIXED) Result else Message,
      actual' = actual.set(chosen, Me),
      view' = view,                                   // 写しは裏の読み直しで追いつく
      yielded' = if (holder == OtherYieldable) yielded + 1 else yielded,
      yieldNotices' = if (holder == OtherYieldable) yieldNotices + 1 else yieldNotices,
      buttonsOnMine' = true,
    }
  }

  // 他の人が予約する（LRM を通しても、カレンダーを直接編集しても、写しはあとで追いつく）
  action otherBooks = all {
    nondet g = GPUS.filter(g => actual.get(g) == Nobody).oneOf()
    all {
      actual' = actual.set(g, Other),
      bookedSinceShown' = (bookedSinceShown or shown.contains(g)),
    },
    view' = view, screen' = screen, shown' = shown, viewWhenShown' = viewWhenShown, chosen' = chosen,
    copyWasStale' = copyWasStale,
    outcome' = outcome, results' = results, resultHasDetails' = resultHasDetails, keepCounters,
  }

  // 写しを読み直す（書き込みのあとの裏の読み直し、または5分ごと）
  action refreshView = all {
    view' = actual,
    screen' = screen, shown' = shown, viewWhenShown' = viewWhenShown, actual' = actual, chosen' = chosen,
    bookedSinceShown' = bookedSinceShown, copyWasStale' = copyWasStale,
    outcome' = outcome, results' = results, resultHasDetails' = resultHasDetails, keepCounters,
  }

  // 自分の予約をキャンセルする（確認のあと。通知のボタンは外す）
  action cancelMine = all {
    mine(actual),
    nondet g = GPUS.filter(g => actual.get(g) == Me).oneOf()
    all { actual' = actual.set(g, Nobody), view' = view },
    buttonsOnMine' = false,
    yielded' = yielded, yieldNotices' = yieldNotices,
    screen' = screen, shown' = shown, viewWhenShown' = viewWhenShown, chosen' = chosen,
    bookedSinceShown' = bookedSinceShown, copyWasStale' = copyWasStale,
    outcome' = outcome, results' = results, resultHasDetails' = resultHasDetails,
  }

  // 閉じる（結果、代わりの候補から「条件を変える」、フォーム）
  action close = all {
    screen != Closed and screen != Pending,
    screen' = if (screen == Alternatives) Find else Closed,
    shown' = if (screen == Alternatives) availableIn(view) else shown, viewWhenShown' = view,
    bookedSinceShown' = if (screen == Alternatives) false else bookedSinceShown,
    copyWasStale' = if (screen == Alternatives) (view != actual) else copyWasStale,
    actual' = actual, view' = view, chosen' = chosen,
    outcome' = if (screen == Alternatives) NoOutcome else outcome,
    results' = if (screen == Alternatives) 0 else results,
    resultHasDetails' = if (screen == Alternatives) false else resultHasDetails,
    keepCounters,
  }

  action step = any {
    open, research, pick, submit, complete,
    otherBooks, refreshView, cancelMine, close,
  }

  // ① 並べる候補は、並べたときの写しで空いている（または譲渡可の予約と重なる）
  val candidatesAreAvailable =
    (screen == Find or screen == Alternatives) implies shown.subseteq(availableIn(viewWhenShown))

  // ② 断られるのは、候補を見せたあとに他の人が先に入れたか、候補を見せたときの写しが
  //    カレンダーに追いついていなかったときだけ
  val refusedOnlyWhenBeaten =
    outcome == Refused implies (bookedSinceShown or copyWasStale)

  // ③ 断られたら、閉じずに代わりの候補を出す
  val refusalOffersAlternatives =
    (outcome == Refused and screen != Closed and screen != Find and screen != Confirm and screen != Pending)
      implies screen == Alternatives

  // ④ 譲渡可の予約から時間を譲ってもらったら、元の予約者に必ず知らせる
  val yieldIsAlwaysNotified = yielded == yieldNotices

  // ⑤ 結果は1回だけ。予約できたら詳細つき
  val oneResultWithDetails =
    results <= 1 and (outcome == Reserved implies resultHasDetails)

  // ⑥ 押せるボタンは、生きている予約にだけ付く
  val buttonsOnlyOnLive = buttonsOnMine implies mine(actual)

  val allPromises =
    candidatesAreAvailable and refusedOnlyWhenBeaten and refusalOffersAlternatives
      and yieldIsAlwaysNotified and oneResultWithDetails and buttonsOnlyOnLive
}

module improved {
  import find_flow(FIXED = true).*
}

module previous {
  import find_flow(FIXED = false).*
}
