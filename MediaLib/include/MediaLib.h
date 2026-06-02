#pragma once

#ifdef MEDIALIB_EXPORTS
#define MCX_DESPC extern "C" __declspec(dllexport)
#else
#define MCX_DESPC extern "C" __declspec(dllimport)
#endif

typedef enum _MediaEvent
{
	EV_PlayerFinished,
	EV_PlayerPosChanged,
	EV_PlayerClosed,
	EV_PlayerTranscodeStart
}MediaEvent;

typedef enum _EncodeRC
{
	ER_None,
	ER_CQP,
	ER_AVBR,
	ER_CBR
}EncodeRC;

#define MEDIA_TYPE_VIDEO	0x0070
#define MEDIA_TYPE_AUDIO	0x0071
#define MEDIA_TYPE_INFO		0x0072

#define PLAYER_FLAG_PLAYING			0x0001
#define PLAYER_FLAG_PAUSE			0x0002
#define PLAYER_FLAG_FINISHED		0x0004
#define PLAYER_FLAG_OPENING			0x0008

#define PLAYER_FLAG_VFLUSH			0x0010
#define PLAYER_FLAG_AFLUSH			0x0020

#define PLAYER_FLAG_PURE_AUDIO		0x0100
#define PLAYER_FLAG_STREAM			0x0200

#define PLAYER_FLAG_SEEKABLE		0x1000

#define LATENCY_LOW 0
#define LATENCY_BALANCED 1
#define LATENCY_HIGH 2

#define RC_MODE_CBR 0
#define RC_MODE_VBR 1
#define RC_MODE_CQP 2

typedef void (*VideoDisplayCallback)(const uint8_t* data, int width, int height, int stride, void* userdata);
typedef void (*AudioOutputCallback)(const uint8_t* data, size_t bytes, int channels, int sampleRate, void* userdata);
typedef void (*MediaEventCallback)(int ev, const uint8_t* data, size_t len, void* userdata);
typedef void (*MediaEncodeCallback)(int type, const uint8_t* data, size_t len, int flags, int64_t timeStamp, void* userdata);

typedef int(*ReadCallback)(void* userdata, uint8_t* buf, int buf_size);
typedef int64_t(*SeekCallback)(void* userdata, int64_t offset, int whence);

typedef void (*AudioInputCallback)(uint8_t* pcm, size_t bytes, void* userdata);

typedef struct _PlayerOutputContext
{
	VideoDisplayCallback fnVideoDisplay;
	AudioOutputCallback fnAudioOutput;
	MediaEventCallback fnEventNotify;
	void* userdata;
} PlayerOutputContext;

typedef struct _EncodeParameter
{
	int width;
	int height;

	/*
	* +------+------+-------------+
	* |  8   |  8   |      16     |
	* +------+------+-------------+
	* |  er  |  eq  |  br/cqp/crf |
	* +------+------+-------------+
	*/
	//eq -> 1~8
	//br -> bitRate(Kbps)
	uint32_t quality;

	int channels;
	int sampleRate;
} EncodeParameter;

typedef struct _RawFrame
{
	int width;
	int height;
	int stride;
	uint8_t* data;
} RawFrame;

typedef struct _D3D11Frame
{
	int width;
	int height;
	HANDLE sharedHandle;
	RawFrame* thumbnail;
} D3D11Frame;

#define MCX_Initialize Func_e225f1d9
#define MCX_Uninitialize Func_42e23edc
#define MCX_EnumVideoInputDevices Func_b2001806
#define MCX_EnumAudioInputDevices Func_259f3b01
#define MCX_Player_Create Func_c02a2bc7
#define MCX_Player_OpenFile Func_ed57df05
#define MCX_Player_OpenConfig Func_9c39f85b
#define MCX_Player_OpenIO Func_dc0413fd
#define MCX_Player_Close Func_bffe29a9
#define MCX_Player_Flush Func_6a0147b6
#define MCX_Player_Destroy Func_f51e8cbd
#define MCX_Player_SetProperty Func_52203d84
#define MCX_Player_GetProperty Func_11c7be78
#define MCX_Player_PushPacket Func_21bebc0b
#define MCX_Player_SetTranscode Func_2eb51402
#define MCX_VideoEncoder_Create Func_ad254e31
#define MCX_VideoEncoder_PushFrame Func_f3c87c08
#define MCX_VideoEncoder_Destroy Func_817dfc67
#define MCX_VideoEncoder_GetConfig Func_10da6253
#define MCX_VideoEncoder_GenerateKeyFrame Func_264ee51c
#define MCX_VideoEncoder_SetPause Func_88d97fa7
#define MCX_AudioEncoder_Create Func_85191bec
#define MCX_AudioEncoder_PushFrame Func_1babb3e3
#define MCX_AudioEncoder_Destroy Func_57eb8182
#define MCX_AudioEncoder_GetConfig Func_38bd9a2e
#define MCX_AudioEncoder_SetPause Func_2cf7a822
#define MCX_VideoSource_Create Func_c74303e2
#define MCX_VideoSource_GetSize Func_c640f989
#define MCX_VideoSource_Destroy Func_df526838
#define MCX_VideoSource_SetWindow Func_5c1368fb
#define MCX_AudioSource_Create Func_aec6863d
#define MCX_AudioSource_Start Func_5bc3bcd7
#define MCX_AudioSource_SetNS Func_5bbbcf36
#define MCX_AudioSource_Destroy Func_b74635f3
#define MCX_Muxer_CreateFromEncoder Func_91fe529f
#define MCX_Muxer_CreateFromConfig Func_26a3ea55
#define MCX_Muxer_PushPkt Func_88970ea6
#define MCX_Muxer_Destroy Func_c790d141
#define MCX_Muxer_IsReady Func_f801da03
#define MCX_MergeVideos Func_a3710c16
#define MCX_ScreenRecorder_Create Func_53adedd0
#define MCX_ScreenRecorder_Destroy Func_f91a8fe6
#define MCX_ScreenRecorder_GetConfig Func_e1e9d192
#define MCX_ScreenRecorder_SetPause Func_f4088306
#define MCX_ScreenRecorder_GenerateKeyFrame Func_fffed77b
#define MCX_IsKeyFrame Func_19a0c037
#define MCX_ResizeFrame Func_3c174524
#define MCX_ResizeFree Func_01d2295b
#define MCX_ResampleFrame Func_4d174535
#define MCX_ResampleFree Func_a01c4146

#define MCX_PcmPlayer_Create Func_7c514be7
#define MCX_PcmPlayer_StartPlay Func_a44fe477
#define MCX_PcmPlayer_SetPause Func_d2fbc2dd
#define MCX_PcmPlayer_SetMute Func_b8d0033a
#define MCX_PcmPlayer_Destroy Func_3629b0dd

#define MCX_OnvifCamera_Open Func_c1de2263
#define MCX_OnvifCamera_Destroy Func_8892655b
#define MCX_OnvifCamera_GetRtspUrl Func_92fadead
#define MCX_MRCamera_Open Func_77301480
#define MCX_MRCamera_Destroy Func_0d06fe58
#define MCX_MRCamera_StartMedia Func_9e4bfddc
#define MCX_MRCamera_3DLocate Func_b5e9b0fd
#define MCX_GosuncnCamera_Open Func_f19a669e
#define MCX_GosuncnCamera_Destroy Func_943883b6
#define MCX_GosuncnCamera_3DLocate Func_234be21b
#define MCX_GosuncnCamera_GetRtspUrl Func_d5862328


MCX_DESPC void MCX_Initialize(void* logger);
MCX_DESPC void MCX_Uninitialize();
MCX_DESPC wchar_t* MCX_EnumVideoInputDevices();
MCX_DESPC wchar_t* MCX_EnumAudioInputDevices();

//media player
MCX_DESPC void* MCX_Player_Create(PlayerOutputContext* oc);
MCX_DESPC BOOL MCX_Player_OpenFile(void* player, const wchar_t* filePath);
MCX_DESPC BOOL MCX_Player_OpenConfig(void* player, const wchar_t* cfg);
MCX_DESPC BOOL MCX_Player_OpenIO(void* player, ReadCallback fnRead, SeekCallback fnSeek, void* userdata);
MCX_DESPC BOOL MCX_Player_Close(void* player);
MCX_DESPC void MCX_Player_Flush(void* player);
MCX_DESPC void MCX_Player_Destroy(void* player);
MCX_DESPC void MCX_Player_SetProperty(void* player, const wchar_t* propKey, const wchar_t* propVal);
MCX_DESPC BOOL MCX_Player_GetProperty(void* player, const wchar_t* propKey, wchar_t* propVal);
MCX_DESPC void MCX_Player_PushPacket(void* player, int type, const uint8_t* pkt, size_t len, int64_t timeStamp);
MCX_DESPC void MCX_Player_SetTranscode(void* player, MediaEncodeCallback fnEncode, EncodeParameter* ep);

//video encoder
MCX_DESPC void* MCX_VideoEncoder_Create(const wchar_t* cfg, MediaEncodeCallback fnEncode, void* userdata);
MCX_DESPC void MCX_VideoEncoder_PushFrame(void* encoder, int width, int height, int stride, const void* data, int64_t timeStamp);
MCX_DESPC void MCX_VideoEncoder_Destroy(void* encoder);
MCX_DESPC BOOL MCX_VideoEncoder_GetConfig(void* encoder, wchar_t* cfg);
MCX_DESPC void MCX_VideoEncoder_GenerateKeyFrame(void* encoder);
MCX_DESPC void MCX_VideoEncoder_SetPause(void* encoder, BOOL bPause);

//audio encoder
MCX_DESPC void* MCX_AudioEncoder_Create(const wchar_t* cfg, MediaEncodeCallback fnEncode, void* userdata);
MCX_DESPC void MCX_AudioEncoder_PushFrame(void* encoder, const void* data, size_t len);
MCX_DESPC void MCX_AudioEncoder_Destroy(void* encoder);
MCX_DESPC BOOL MCX_AudioEncoder_GetConfig(void* encoder, wchar_t* cfg);
MCX_DESPC void MCX_AudioEncoder_SetPause(void* encoder, BOOL bPause);

MCX_DESPC void* MCX_VideoSource_Create(const wchar_t* cfg, VideoDisplayCallback fnCallback, void* userdata);
MCX_DESPC BOOL MCX_VideoSource_GetSize(void* source, int* pw, int* ph, int* ps);
MCX_DESPC void MCX_VideoSource_Destroy(void* source);
MCX_DESPC void MCX_VideoSource_SetWindow(void* source, HWND hWnd);

MCX_DESPC void* MCX_AudioSource_Create(const wchar_t* cfg, AudioOutputCallback fnCallback, void* userdata);
MCX_DESPC void MCX_AudioSource_Start(void* source);
MCX_DESPC void MCX_AudioSource_SetNS(void* source, int level);
MCX_DESPC void MCX_AudioSource_Destroy(void* source);

MCX_DESPC void* MCX_PcmPlayer_Create(const wchar_t* cfg, AudioInputCallback fnCallback, void* userdata);
MCX_DESPC void MCX_PcmPlayer_StartPlay(void* ctx);
MCX_DESPC void MCX_PcmPlayer_SetPause(void* ctx, BOOL bp);
MCX_DESPC void MCX_PcmPlayer_SetMute(void* ctx, BOOL bm);
MCX_DESPC void MCX_PcmPlayer_Destroy(void* ctx);

MCX_DESPC void* MCX_Muxer_CreateFromEncoder(const wchar_t* filePath, void* videoEncoder, void* audioEncoder);
MCX_DESPC void* MCX_Muxer_CreateFromConfig(const wchar_t* filePath, const wchar_t* cfg);
MCX_DESPC void MCX_Muxer_PushPkt(void* muxer, int type, const uint8_t* data, size_t len, int flags, int64_t timeStamp);
MCX_DESPC void MCX_Muxer_Destroy(void* muxer);
MCX_DESPC BOOL MCX_Muxer_IsReady(void* muxer);
MCX_DESPC BOOL MCX_MergeVideos(const wchar_t* destfile, const char* files, char* info);

MCX_DESPC void* MCX_ScreenRecorder_Create(const wchar_t* cfg, const wchar_t* filePath, MediaEncodeCallback fnEncode, void* userdata);
MCX_DESPC void MCX_ScreenRecorder_Destroy(void* recorder);
MCX_DESPC BOOL MCX_ScreenRecorder_GetConfig(void* recorder, wchar_t* cfg);
MCX_DESPC void MCX_ScreenRecorder_SetPause(void* recorder, BOOL bp);
MCX_DESPC void MCX_ScreenRecorder_GenerateKeyFrame(void* recorder);

MCX_DESPC BOOL MCX_IsKeyFrame(const uint8_t* data, size_t len);
MCX_DESPC void* MCX_ResizeFrame(void* ctx, const uint8_t* pS, int sw, int sh, int linesize, int dw, int dh, uint8_t* pD, const char* format);
MCX_DESPC void MCX_ResizeFree(void* ctx);
MCX_DESPC void* MCX_ResampleFrame(void* ctx, const uint8_t* inPcm, int inSize, int inSampleRate, int inChannels, const char* inFmt, uint8_t* outPcm, int* outSize, int outSampleRate, int outChannels, const char* outFmt);
MCX_DESPC void MCX_ResampleFree(void* ctx);

typedef struct _ICameraController
{
	virtual const char* getType() = 0;
	virtual void gotoHome() = 0;
	virtual void startPTZ(float x, float y, float z) = 0;
	virtual void stopPTZ() = 0;
	virtual void setAutoFocus(bool bAuto) = 0;
	virtual void startFocus(float speed) = 0;
	virtual void stopFocus() = 0;
	virtual void setPreset(int pos) = 0;
	virtual void gotoPreset(int pos) = 0;
	virtual void ptz3DLocate(double frameX, double frameY, double frameWidth, double frameHeight, bool bZoomIn) = 0;
}ICameraController;

MCX_DESPC ICameraController* MCX_OnvifCamera_Open(const char* url, const char* user, const char* pwd);
MCX_DESPC void MCX_OnvifCamera_Destroy(void* ctx);
MCX_DESPC BOOL MCX_OnvifCamera_GetRtspUrl(void* ctx, char* url);

MCX_DESPC ICameraController* MCX_MRCamera_Open(const char* addr, int port, const char* user, const char* pwd);
MCX_DESPC void MCX_MRCamera_Destroy(void* ctx);
MCX_DESPC BOOL MCX_MRCamera_StartMedia(void* ctx, MediaEncodeCallback fnCallback, void* userdata);

MCX_DESPC ICameraController* MCX_GosuncnCamera_Open(const char* addr, const char* user, const char* pwd);
MCX_DESPC void MCX_GosuncnCamera_Destroy(void* ctx);
MCX_DESPC BOOL MCX_GosuncnCamera_GetRtspUrl(void* ctx, char* url);

