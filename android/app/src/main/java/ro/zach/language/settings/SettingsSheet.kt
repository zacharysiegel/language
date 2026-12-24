package ro.zach.language.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import ro.zach.language.core.AudioEngineRecord
import ro.zach.language.core.CoursePublication
import ro.zach.language.core.SettingsRecord
import ro.zach.language.core.VoiceSourceAttributionRecord
import ro.zach.language.core.zonosVoiceAttributions
import ro.zach.language.coursedata.CourseStore
import ro.zach.language.coursedata.LocalCourseStore
import ro.zach.language.design.ChoiceButton
import ro.zach.language.design.ChoiceMarkKind
import ro.zach.language.design.Glyph
import ro.zach.language.design.GlyphKind
import ro.zach.language.design.LanguageColors
import ro.zach.language.design.LanguageSpacing
import ro.zach.language.design.LanguageText
import ro.zach.language.design.LanguageType
import ro.zach.language.design.MicroLabel
import ro.zach.language.design.PageHeader
import ro.zach.language.design.PendingActivity
import ro.zach.language.design.SquareButtonPendingKind
import ro.zach.language.design.SquareTextButton
import ro.zach.language.design.SquareToggle
import ro.zach.language.design.TextLink
import ro.zach.language.design.pendingAccessibility
import ro.zach.language.design.readableWidth
import ro.zach.language.design.rememberPendingActivity
import ro.zach.language.progressdata.LocalProgressStore
import ro.zach.language.progressdata.ProgressStore

const val UPDATE_CHECKING_MESSAGE: String = "Checking for updated course content…"
const val UPDATE_CHECK_MESSAGE_TEST_TAG: String = "update-check-message"
const val VOICE_CREDITS_TEST_TAG: String = "voice-credits"
private const val UPDATE_CHECKING_STATE_DESCRIPTION: String = "Checking"

/** The settings page's content; `courseId` is the course open behind it. */
@Composable
fun SettingsSheet(courseId: String?, modifier: Modifier = Modifier) {
    Column(modifier = modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Column(
            modifier = Modifier.readableWidth().padding(LanguageSpacing.spaceMd),
            verticalArrangement = Arrangement.spacedBy(LanguageSpacing.spaceLg),
        ) {
            PageHeader(caption = null, title = "Settings")
            VoiceSection(courseId)
            SpeedSection()

            if (courseId != null) {
                CourseContentSection(courseId)
            }

            VoiceCreditsSection()
        }
    }
}

/** A voice the recordings can be played in. */
private data class VoiceOption(val identifier: String, val title: String, val detail: String, val engine: AudioEngineRecord)

private val voiceOptions: List<VoiceOption> = listOf(
    VoiceOption(identifier = "auto", title = "Auto", detail = "The Zonos voices; for a clip they lack, the macOS voice for one- and two-word clips and the Kokoro voice for longer ones", engine = AudioEngineRecord.AUTO),
    VoiceOption(identifier = "kokoro", title = "Neural (Kokoro)", detail = "Every clip in the Kokoro neural voice", engine = AudioEngineRecord.KOKORO),
    VoiceOption(identifier = "macos_say", title = "macOS", detail = "Every clip in the macOS voices", engine = AudioEngineRecord.MACOS_SAY),
    VoiceOption(identifier = "zonos", title = "Neural (Zonos)", detail = "Every clip in the Zonos neural voices", engine = AudioEngineRecord.ZONOS),
)

/** The options the course's shown publication allows; every option when no publication is shown. */
private fun offeredVoiceOptions(courseStore: CourseStore, courseId: String?): List<VoiceOption> {
    val publication: CoursePublication = courseId?.let { shownCourseId: String -> courseStore.shownPublication(shownCourseId) }
        ?: return voiceOptions
    val choices: List<AudioEngineRecord> = publication.audioEngineChoices()

    return voiceOptions.filter { option: VoiceOption -> option.engine in choices }
}

@Composable
private fun VoiceSection(courseId: String?) {
    val progressStore: ProgressStore = LocalProgressStore.current
    val courseStore: CourseStore = LocalCourseStore.current
    val chosenEngine: AudioEngineRecord = progressStore.settings().audioEngine
    val offeredOptions: List<VoiceOption> = offeredVoiceOptions(courseStore, courseId)

    if (offeredOptions.isEmpty()) {
        return
    }

    Column(verticalArrangement = Arrangement.spacedBy(LanguageSpacing.spaceSm)) {
        MicroLabel(text = "Voice")

        for (option in offeredOptions) {
            val isChosen: Boolean = option.engine == chosenEngine

            ChoiceButton(
                mark = if (isChosen) ChoiceMarkKind.Selected else ChoiceMarkKind.Unmarked,
                onClick = { progressStore.updateSettings { settings: SettingsRecord -> settings.copy(audioEngine = option.engine) } },
                modifier = Modifier.testTag("voice-${option.identifier}"),
            ) { contentColor ->
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(LanguageSpacing.spaceXs)) {
                    LanguageText(text = option.title, style = LanguageType.bodyText, color = contentColor)
                    LanguageText(text = option.detail, style = LanguageType.captionText, color = LanguageColors.inkMuted)
                }

                if (isChosen) {
                    Glyph(glyph = GlyphKind.Check, color = LanguageColors.accentActive)
                }
            }
        }
    }
}

@Composable
private fun SpeedSection() {
    val progressStore: ProgressStore = LocalProgressStore.current

    Column(verticalArrangement = Arrangement.spacedBy(LanguageSpacing.spaceSm)) {
        MicroLabel(text = "Speed")

        SquareToggle(
            isOn = progressStore.settings().slowAudio,
            onToggle = { isOn: Boolean -> progressStore.updateSettings { settings: SettingsRecord -> settings.copy(slowAudio = isOn) } },
        ) {
            LanguageText(text = "Slow audio", style = LanguageType.bodyText)
        }
    }
}

@Composable
private fun CourseContentSection(courseId: String) {
    val courseStore: CourseStore = LocalCourseStore.current
    val publication: CoursePublication? = courseStore.shownPublication(courseId)
    val updateCheck: PendingActivity = rememberPendingActivity()

    /* Only a check started here reports; the message left by the read at launch is not shown. */
    var checkOutcomeMessage: String? by remember(courseId) { mutableStateOf(null) }
    val checkForUpdatedContent: () -> Unit = {
        updateCheck.run {
            checkOutcomeMessage = null
            courseStore.refresh(courseId)
            checkOutcomeMessage = courseStore.updateMessage(courseId)
        }
    }

    Column(verticalArrangement = Arrangement.spacedBy(LanguageSpacing.spaceSm)) {
        MicroLabel(text = "Course content")

        if (publication != null) {
            LanguageText(text = "Published as ${publication.publicationLabel()}", style = LanguageType.dataText, modifier = Modifier.testTag("publication-label"))
            LanguageText(text = publicationSourceText(publication), style = LanguageType.captionText, color = LanguageColors.inkMuted)
        }

        UpdateCheckButton(isPending = updateCheck.isIndicated(), onClick = checkForUpdatedContent)

        val message: String? = if (updateCheck.isIndicated()) UPDATE_CHECKING_MESSAGE else checkOutcomeMessage

        if (message != null) {
            LanguageText(
                text = message,
                style = LanguageType.captionText,
                color = LanguageColors.inkMuted,
                modifier = Modifier
                    .semantics { liveRegion = LiveRegionMode.Polite }
                    .testTag(UPDATE_CHECK_MESSAGE_TEST_TAG),
            )
        }
    }
}

private fun publicationSourceText(publication: CoursePublication): String {
    return if (publication.isEmbedded()) "Embedded" else "Downloaded from ${publication.repositoryBaseUrl()}"
}

@Composable
private fun VoiceCreditsSection() {
    Column(modifier = Modifier.testTag(VOICE_CREDITS_TEST_TAG), verticalArrangement = Arrangement.spacedBy(LanguageSpacing.spaceSm)) {
        MicroLabel(text = "Voice credits")

        for (attribution in zonosVoiceAttributions()) {
            VoiceCredit(attribution)
        }
    }
}

@Composable
private fun VoiceCredit(attribution: VoiceSourceAttributionRecord) {
    val uriHandler: UriHandler = LocalUriHandler.current

    Column(verticalArrangement = Arrangement.spacedBy(LanguageSpacing.spaceXs)) {
        LanguageText(text = attribution.derivationStatement, style = LanguageType.captionText, color = LanguageColors.inkMuted)
        TextLink(text = attribution.licenceName, onClick = { uriHandler.openUri(attribution.licenceUrl) })
        TextLink(text = attribution.datasetUrl, onClick = { uriHandler.openUri(attribution.datasetUrl) })
    }
}

@Composable
private fun UpdateCheckButton(isPending: Boolean, onClick: () -> Unit) {
    SquareTextButton(
        text = "Check for updated course content",
        isCompact = true,
        pending = if (isPending) SquareButtonPendingKind.PendingInPlaceOfLabel else SquareButtonPendingKind.NotPending,
        onClick = onClick,
        modifier = Modifier
            .pendingAccessibility(isIndicated = isPending, value = UPDATE_CHECKING_STATE_DESCRIPTION)
            .testTag("check-for-updated-content"),
    )
}
