// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
package work.mailcraft.android

/** What a link offers: the core said which addresses it has, nothing is read from them here. */
internal enum class LinkChoice { Open, OpenOriginal, CopyOriginal }

/** The choices for [link]: the two for its original only where tracking codes came off. */
internal fun linkChoices(link: LinkInfo): List<LinkChoice> =
    if (link.original == null) listOf(LinkChoice.Open) else LinkChoice.entries

/** [LinkChoice] in the owner's words. */
internal fun LinkChoice.label(texts: Texts): String = when (this) {
    LinkChoice.Open -> texts.t("Open")
    LinkChoice.OpenOriginal -> texts.t("Open Original Link")
    LinkChoice.CopyOriginal -> texts.t("Copy Original Link")
}

/** [this] link as it was written. */
internal fun LinkInfo.asWritten(): LinkInfo = original?.let { LinkInfo(goes, it) } ?: this

/** The links as they open: as written when the owner has "Remove tracking codes" off. */
internal fun linksFor(links: Map<String, LinkInfo>, removeCodes: Boolean): Map<String, LinkInfo> =
    if (removeCodes) links else links.mapValues { it.value.asWritten() }

/** What a screen reader is offered for the links of a text: each place once, and each original once. */
internal fun linkActions(links: List<LinkRange>): List<Pair<LinkChoice, LinkInfo>> {
    val all = links.map { it.link }
    val open = all.distinctBy { it.shown }.map { LinkChoice.Open to it }
    val written = all.filter { it.original != null }.distinctBy { it.original }
    return open + written.flatMap { link -> linkChoices(link).filter { it != LinkChoice.Open }.map { it to link } }
}
