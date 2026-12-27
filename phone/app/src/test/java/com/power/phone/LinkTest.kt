package com.power.phone

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class LinkTest {
    @Test
    fun onlyAWholePairingCodeIsTaken() {
        val hex = "ab".repeat(32)
        val pairing = Pairing.parse(" power://pair?h=192.168.1.5,100.101.1.2&p=8176&f=$hex&t=$hex\n")!!
        assertEquals(listOf("192.168.1.5", "100.101.1.2"), pairing.hosts)
        assertEquals(32, pairing.token.size)
        assertNull(Pairing.parse("h=1.2.3.4&p=8176&f=$hex&t=$hex"))
        assertNull(Pairing.parse("power://pair?h=1.2.3.4&p=8176&f=$hex&t=abcd"))
        assertNull(Pairing.parse("power://pair?h=&p=8176&f=$hex&t=$hex"))
        assertNull(Pairing.parse("power://pair?h=1.2.3.4&p=99999&f=$hex&t=$hex"))
    }
}
