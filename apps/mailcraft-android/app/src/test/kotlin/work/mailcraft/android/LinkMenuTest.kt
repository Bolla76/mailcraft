// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
package work.mailcraft.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

private const val WRITTEN = "https://shop.example/?id=7&utm_source=letter"
private const val CLEAN = "https://shop.example/?id=7"

class LinkMenuTest {
    private val cleaned = LinkInfo(LinkGoes.Browser, CLEAN, WRITTEN)
    private val plain = LinkInfo(LinkGoes.Browser, CLEAN)

    @Test
    fun aLinkWithCodesTakenOffOffersItsOriginal() {
        assertEquals(listOf(LinkChoice.Open, LinkChoice.OpenOriginal, LinkChoice.CopyOriginal), linkChoices(cleaned))
        assertEquals(listOf(LinkChoice.Open), linkChoices(plain))
        assertEquals(LinkInfo(LinkGoes.Browser, WRITTEN), cleaned.asWritten())
        assertEquals(plain, plain.asWritten())
    }

    @Test
    fun withTheSwitchOffEveryLinkOpensAsWritten() {
        val links = mapOf(WRITTEN to cleaned)
        assertEquals(links, linksFor(links, removeCodes = true))
        assertEquals(mapOf(WRITTEN to LinkInfo(LinkGoes.Browser, WRITTEN)), linksFor(links, removeCodes = false))
    }

    @Test
    fun theSwitchStartsOnAndIsKept() {
        assertTrue(readingPrefsFrom { _, default -> default }.removeTrackingCodes)
        val off = readingPrefsFrom { key, default -> if (key == "remove_tracking_codes") false else default }
        assertFalse(off.removeTrackingCodes)
    }

    @Test
    fun aScreenReaderIsOfferedTheOriginalToo() {
        val labels = linkActionLabels(EnglishTexts, listOf(LinkRange(0, 1, cleaned)))
        val expected = listOf("Open link: $CLEAN", "Open Original Link: $WRITTEN", "Copy Original Link: $WRITTEN")
        assertEquals(expected, labels)
    }
}
