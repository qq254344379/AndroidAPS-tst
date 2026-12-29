package info.nightscout.comboctl.main

import info.nightscout.comboctl.base.ApplicationLayer
import info.nightscout.comboctl.base.ApplicationLayer.CMDDeliverBolusType
import info.nightscout.comboctl.base.ApplicationLayer.CMDHistoryEventDetail
import kotlinx.datetime.UtcOffset
import kotlinx.datetime.toLocalDateTime
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlin.time.ExperimentalTime
import kotlin.time.Instant

/**
 * The bolus that shows up in the history delta after an unknown outcome has to be recognized as
 * the one that was requested, and only as that one. Everything else must keep counting as an
 * unknown bolus, because refusing the new bolus is the safe answer there (#5359, #5377).
 */
@OptIn(ExperimentalTime::class)
class PendingBolusCredentialMatchTest {
    private val utcOffset = UtcOffset.ZERO
    private val requestedAt = Instant.fromEpochMilliseconds(1_766_000_000_000L)

    private fun credential(totalAmount: Int) = PendingBolusCredential(
        totalAmount = totalAmount,
        requestedAt = requestedAt,
        bolusType = CMDDeliverBolusType.STANDARD_BOLUS
    )

    private fun deltaEntry(detail: CMDHistoryEventDetail, offsetInMs: Long) =
        ApplicationLayer.CMDHistoryEvent(
            timestamp = Instant.fromEpochMilliseconds(requestedAt.toEpochMilliseconds() + offsetInMs).toLocalDateTime(utcOffset),
            eventCounter = 1,
            detail = detail
        )

    @Test
    fun `amount matching within the window is recognized`() {
        val delta = listOf(
            deltaEntry(CMDHistoryEventDetail.StandardBolusInfused(bolusAmount = 60, manual = false), 2 * 60 * 1000L)
        )
        assertTrue(delta.matchesPendingBolus(credential(totalAmount = 60), utcOffset))
    }

    @Test
    fun `requested entry without infusion is recognized too`() {
        // The pump may have carried the request out while the connection broke before the
        // infusion was reported, so the requested entry alone has to be recognized.
        val delta = listOf(
            deltaEntry(CMDHistoryEventDetail.StandardBolusRequested(bolusAmount = 60, manual = false), 60 * 1000L)
        )
        assertTrue(delta.matchesPendingBolus(credential(totalAmount = 60), utcOffset))
    }

    @Test
    fun `extended bolus start is recognized by its total amount`() {
        val delta = listOf(
            deltaEntry(CMDHistoryEventDetail.ExtendedBolusStarted(totalBolusAmount = 60, totalDurationMinutes = 60, manual = false), 60 * 1000L)
        )
        assertTrue(delta.matchesPendingBolus(credential(totalAmount = 60), utcOffset))
    }

    @Test
    fun `amount that does not match is not recognized`() {
        val delta = listOf(
            deltaEntry(CMDHistoryEventDetail.StandardBolusInfused(bolusAmount = 20, manual = false), 2 * 60 * 1000L)
        )
        assertFalse(delta.matchesPendingBolus(credential(totalAmount = 60), utcOffset))
    }

    @Test
    fun `entry outside the window is not recognized`() {
        val delta = listOf(
            deltaEntry(CMDHistoryEventDetail.StandardBolusInfused(bolusAmount = 60, manual = false), 90 * 60 * 1000L)
        )
        assertFalse(delta.matchesPendingBolus(credential(totalAmount = 60), utcOffset))
    }

    @Test
    fun `entry that is not about a bolus is not recognized`() {
        val delta = listOf(
            deltaEntry(CMDHistoryEventDetail.NewDateTimeSet(dateTime = Instant.fromEpochMilliseconds(requestedAt.toEpochMilliseconds()).toLocalDateTime(utcOffset)), 60 * 1000L)
        )
        assertFalse(delta.matchesPendingBolus(credential(totalAmount = 60), utcOffset))
    }

    @Test
    fun `empty delta is not recognized`() {
        assertFalse(emptyList<ApplicationLayer.CMDHistoryEvent>().matchesPendingBolus(credential(totalAmount = 60), utcOffset))
    }
}