# The built-in design

One ribbon runs through the whole post. It folds into what each picture is about, and the look takes care of itself: only write the words.

A post is `{"lang", "color", "slides": [{"t": "cover", "title": "..."}, ...]}`. `lang` is `en`, `tr` or `ar`; Arabic is laid out right to left by itself. One language per post.

`color` is the set of colours, one for the whole post: `field` (green, yellow and pink), `brick` (pink, red and orange), `day` (light, blue), `night` (dark blue, orange). Leave it out when the account has its own `colors`.

| `t` | Fields | Use it for |
|---|---|---|
| `cover` | title | The first slide. 3 to 8 words |
| `step` | title, body | One idea. Title up to 6 words, body up to 30. It numbers itself |
| `list` | title, items (2 to 5) | A short list. Title up to 6 words, each line up to 7 |
| `versus` | before, after, beforeLabel, afterLabel (labels optional) | The wrong way and the right way. Up to 10 words each |
| `number` | number, text | One true number, 6 characters at most, and one sentence about it |
| `quote` | text, by (optional) | One line worth keeping, up to 16 words. Only words somebody really said, or your own |
| `photo` | photo, caption (optional), text (optional) | A photo. Caption up to 5 words, text up to 14 |
| `end` | title, text | The last slide: one question or one next step |
| `story` | title, text (optional) | A story, tall |
| `reel` | title, photo (optional) | The cover of a reel, tall. Up to 7 words |

A carousel is a `cover`, 2 to 6 slides in between and an `end`. Mix the slides, don't repeat one template all the way through.

`*Stars*` around a word underline it with the ribbon. Once per slide at most, in a title.

Words:
- Start with the thing itself. One idea per slide. Short sentences, everyday words.
- No long dashes, emoji, hashtags or web addresses in the pictures.
- Write every language fresh, the way people there say it. Don't translate word for word.
- Never invent a number, a client, a quote or a result. Never leave a [blank].
- A `photo` is the name of a file in the post's own folder. Without a file, don't use the photo slide.

When the words don't fit, the app says which slide is too long. Shorten that one.
