package app.freefall.android.security

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PrivacyExclusionListTest {

    @Test
    fun excludesDefaultBankingUpiAndPasswordManagers() {
        val list = PrivacyExclusionList()

        assertEquals("phonepe", list.matchedRule("com.phonepe.app", "Home"))
        assertEquals("gpay", list.matchedRule("com.google.android.apps.nbu.paisa.user", "GPay"))
        assertEquals("tez", list.matchedRule("com.google.android.apps.tez", ""))
        assertEquals("paytm", list.matchedRule("net.one97.paytm", ""))
        assertEquals("bhim", list.matchedRule("in.org.npci.upiapp", "BHIM UPI"))
        assertEquals("cred", list.matchedRule("com.dreamplug.androidapp", "CRED"))
        assertEquals("amazonpay", list.matchedRule("in.amazon.mShop.android.shopping", "AmazonPay"))
        assertEquals("sbi", list.matchedRule("com.sbi.lotusintouch", ""))
        assertEquals("hdfc", list.matchedRule("com.snapwork.hdfc", ""))
        assertEquals("icici", list.matchedRule("com.csam.icici.bank.imobile", ""))
        assertEquals("axis", list.matchedRule("com.axis.mobile", ""))
        assertEquals("1password", list.matchedRule("com.agilebits.onepassword", "1Password"))
        assertEquals("bitwarden", list.matchedRule("com.x8bit.bitwarden", ""))
        assertEquals("keepass", list.matchedRule("keepass2android.keepass2android", ""))
        assertEquals("dashlane", list.matchedRule("com.dashlane", ""))
        assertEquals("lastpass", list.matchedRule("com.lastpass.lpandroid", ""))
        assertEquals("enpass", list.matchedRule("io.enpass.app", ""))
        assertEquals("authy", list.matchedRule("com.authy.authy", ""))

        assertTrue(list.isExcluded("com.phonepe.app", null))
        assertFalse(list.isExcluded("com.android.settings", "Display"))
        assertNull(list.matchedRule("com.android.settings", "Display"))
    }

    @Test
    fun supportsCustomRuleAddAndRemoveWithoutRemovingDefaults() {
        val list = PrivacyExclusionList()

        assertTrue(list.addCustomRule("  Com.MyPrivate.Vault  "))
        assertFalse(list.addCustomRule("com.myprivate.vault"))
        assertTrue(list.isExcluded("com.myprivate.vault", ""))
        assertEquals("com.myprivate.vault", list.matchedRule("com.myprivate.vault", ""))

        assertFalse(list.removeCustomRule("bitwarden"))
        assertTrue(list.isExcluded("com.x8bit.bitwarden", ""))

        assertTrue(list.removeCustomRule("com.myprivate.vault"))
        assertFalse(list.isExcluded("com.myprivate.vault", ""))
    }
}
