# The drover route

The drover route is a space's plan: what the space is for, its steps in order, a marker on each, and which is next. The drover keeps it in a file through `heelr route`, so a drover that's lost doesn't take the plan with it. It's step 1 of [PLAN.md: Building the route](../PLAN.md#building-the-route), built on 2026-12-26. [PLAN.md: The drover route](../PLAN.md#the-drover-route) designs the rest.

```sh
heelr route set --title 'Anchors that follow their lines' --about 'Move an anchor with its line.'
heelr route add anchor-parse 'Parse anchors from a diff'
heelr route next anchor-parse
heelr route show
```

## The file

`route.md` is in the space's state folder. [PLAN.md: The route file](../PLAN.md#the-route-file) shows one.

- **Every text in it is one line.** A command refuses a text that's empty, holds a line break, a tab, or another control character, or starts or ends with white space. Anything else reads back as it was typed. A title such as ``- [DONE] `b`: two`` stays a title, because it follows its own step's id on one line.
- **A step's id** is 1 to 64 lowercase letters and digits, with a `-` between words. `none` is refused, because `next: none` says that no step is next.
- **The reader knows every line of the format,** `run`, `stage`, and `approved` included, and each marker. No command writes those three lines or a marker other than `[DONE]`. A command that changes the route keeps the ones it finds.
- **It takes a hand edit** that adds blank lines, puts a step's lines in another order, or uses Windows line ends. The next change writes the file in its own form.
- **A file it can't read is an error that names the line,** and the file stays as it was. That covers an unknown marker, an id used twice, and a `next` that names a step that's done or missing.
- **A demo's `route.md` isn't a route.** It's what the demo's drover follows, or with `--fake` a few lines that name its script, so `heelr route` can't read it, says so, and leaves it: [Demo](demo.md). Step 2 gives a demo a route that `heelr route` reads.

## The commands

`heelr route --help` lists them, and each prints JSON with `--json`, with `schema` 1. `show` and `journal` run anywhere. The others run in the drover's terminal and the engineer's, and refuse any other agent. A drover changes its own space's route alone.

- **`set` makes the route or changes its head.** A new route needs `--title` and `--about`. Without `--base`, it takes the branch that `origin/HEAD` names in the folder the command runs in, and asks for `--base` when there's none.
- **`add` puts a step last,** unless `--after <id>` or `--first` says where. It doesn't set `next`. While steps wait and none is next, the output says how to set it.
- **`edit` and `move` change a step.** `edit` takes `--title` and `--done-when`.
- **`done` and `remove` refuse a step whose `run` line names a run that isn't done.** No command writes that line yet, and a run with the same name as the step's id doesn't count. So until step 2, neither command knows of a step's run. A run is done once `heelr run done` recorded it. One that no live terminal, news, or progress names doesn't count, because `heelr clean` removed what was left of it, or it never started.
- **`next` moves on** when its step is done or removed: to the first step after it with no marker, then from the route's start, then to `none`.
- **`note` records a reason in the journal.** It needs no route, and can hold line breaks.
- **Each command that changes the route prints it as it then stands,** the position first, such as "2 of 4 steps done. `anchor-move` is active, and `docs` is next." The JSON also holds `health`, which is `null` until branch health is built.

## The journal

`journal.jsonl` is beside the file, and only grows. Each change adds a line with its time, the terminal's role, what the command did, the step, and each new value. A removed step's line holds the last title it had. A change that leaves the route as it was adds none. No session reads the journal when it opens: `heelr route journal` prints it, and `--step <id>` prints one step's lines, even once the step is removed. Those are the lines about the step, and each line whose change made it next, whichever command moved `next`.

A command holds `route.lock` from before it reads the route until the journal has its line, so two at once each keep the other's change. When the journal can't be written, the route goes back as it was. `heelr route show` takes no lock, because the file is replaced whole.

## The drover

The drover's template tells it to read the route when it opens, to make one when there's none, and to change it only through `heelr route`. It also tells it to write down each decision as the engineer makes it, other than one on a finding, which goes in `heelr review decide`: [Review](review.md). Until 2026-12-26 the template kept the plan in the drover's conversation.

## Not built

`heelr run start --step`, markers that follow a run, `heelr route accept`, branch health, `--stage`, `heelr pr open`, and the route in the panel and on the progress page are later steps. Until then a step's marker is `[DONE]`, from `heelr route done`, or none.
