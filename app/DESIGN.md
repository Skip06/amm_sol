# Current design language

Current is the browser interface for the Solana AMM in this repository. A user should be able to identify the pool and network, enter an amount, see the output and the executable minimum, and approve the corresponding transaction. The local demo follows the same quote rules with sample balances.

## What the references contributed

| Reference                             | Observed pattern                                                                                                                                              | Application in Current                                                                                                                                                                    |
| ------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Lathly, `swappy-20261207-003545.png`  | Heavy geometric display type, compact leading, tight tracking, muted-to-ink line hierarchy, orange terminal punctuation and actions, softly squared controls. | Two oversized headline lines with the second in near-black. Orange anchors the river mark, punctuation, and the transaction action. Navigation uses a shallow, softly rounded well.       |
| Ardia, `swappy-20261207-003701.png`   | Oversized typographic forms against tactile daylight scenery, with simple paper surfaces and a high-contrast action.                                          | A new painted river valley occupies a bounded hero stage. The quiet sky gives the headline room, and a small paper caption keeps the task description readable over the changing terrain. |
| Uniswap, `swappy-20261207-003748.png` | An immediate transaction form, stacked debit and credit amounts, a centered direction control, token identity beside each amount, and one clear commit.       | The swap instrument keeps amounts, token badges, balance, price, minimum output and the commit together. The light warm surfaces and page composition belong to Current.                  |

A paper-first editorial composition balances the landscape with visible transaction controls. A centered exchange would reduce the space available for the oversized type. A full-screen landscape would make controls compete with scenery at smaller widths. The artwork stays inside the stage and the rest of the page uses plain warm paper.

## Typography and palette

- Red Hat Display is self-hosted under the SIL Open Font License. Its geometric counters and heavy black cut approximate the reference typography. Its exact source typefaces cannot be established from the images alone.
- Display headings use weight 900, tight tracking, and close line spacing. The heading scales from 38px to around 102px. Workbench titles use 24px. Body and control labels largely range from 14px to 19px using medium or bold cuts. Amounts use bold tabular figures in the same family. Full addresses use monospace.
- Canvas `#f8f7f2`, white paper `#fffefa`, input well `#f5f3ed`, rule `#e0ddd2`.
- Primary ink `#1f211b`, muted text `#595b51`, accent `#fe662f` with dark text `#21170e`. Evergreen `#35634d` marks confirmation and focus. Dark rust `#982e1c` marks errors. The sage, ochre and river-blue tones live in the illustration.

## Layout and components

The desktop frame uses generous margins, a centered two-link navigation, a split hero, and a single low reserve strip. The exchange instrument is a single raised paper surface with an understated neutral shadow. Its input wells use separate labels, balances and optional Max actions. The section beneath the stage shows the pair, both reserves, the swap fee and a pool change action. Pool selection and slippage use native modal dialogs. Generic live token labels can be matched to copyable mint addresses under the current pool details.

On narrow screens navigation fills a second header row. The headline and instrument stack in reading order, and the reserve strip wraps into two columns. Controls use named labels and visible keyboard focus. The directional control rotates on reversal. Changing quote and reserve figures use a brief restrained transition that is disabled by reduced-motion preferences.

## Artwork

The original valley illustration was generated for Current and optimized as a WebP. The sign of the river gives the app its motif and supplies the only large decoration. The hero art has empty alt text because it contributes no transaction information. Small marks are reserved for the brand, token recognition and control affordances.
