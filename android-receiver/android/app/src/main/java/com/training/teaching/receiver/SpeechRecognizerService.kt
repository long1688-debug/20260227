package com.training.teaching.receiver

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.util.Log
import com.getcapacitor.JSObject
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin
import java.util.Locale

@CapacitorPlugin(name = "SpeechRecognizer")
class SpeechRecognizerService : Plugin() {

    private var speechRecognizer: SpeechRecognizer? = null
    private var isRecognizing = false

    @PluginMethod
    fun startRecognition(call: PluginCall) {
        if (isRecognizing) {
            call.resolve()
            return
        }

        if (!SpeechRecognizer.isRecognitionAvailable(context)) {
            call.reject("语音识别不可用")
            return
        }

        isRecognizing = true
        speechRecognizer = SpeechRecognizer.createSpeechRecognizer(context)

        val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, Locale.getDefault())
            putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
        }

        speechRecognizer?.setRecognitionListener(object : RecognitionListener {
            override fun onReadyForSpeech(params: Bundle?) {}
            override fun onBeginningOfSpeech() {}
            override fun onRmsChanged(rmsdB: Float) {}
            override fun onBufferReceived(buffer: ByteArray?) {}
            override fun onEndOfSpeech() {}
            override fun onError(error: Int) {
                isRecognizing = false
                val ret = JSObject()
                ret.put("event", "error")
                ret.put("code", error)
                notifyListeners("speech-event", ret)
            }
            override fun onResults(results: Bundle?) {
                isRecognizing = false
                val matches = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
                val text = matches?.firstOrNull() ?: ""
                val ret = JSObject()
                ret.put("event", "result")
                ret.put("text", text)
                notifyListeners("speech-event", ret)
            }
            override fun onPartialResults(partialResults: Bundle?) {
                val matches = partialResults?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
                val text = matches?.firstOrNull() ?: ""
                val ret = JSObject()
                ret.put("event", "partial")
                ret.put("text", text)
                notifyListeners("speech-event", ret)
            }
            override fun onEvent(eventType: Int, params: Bundle?) {}
        })

        speechRecognizer?.startListening(intent)
        call.resolve()
    }

    @PluginMethod
    fun stopRecognition(call: PluginCall) {
        isRecognizing = false
        speechRecognizer?.stopListening()
        speechRecognizer?.destroy()
        speechRecognizer = null
        call.resolve()
    }

    override fun handleOnDestroy() {
        speechRecognizer?.destroy()
        speechRecognizer = null
    }
}
