// GStreamer 最小运行时 DLL 清单（用于无 GStreamer 的目标机）
//
// 这份清单覆盖你项目实际用到的 GStreamer 功能：
// - 核心框架（gstreamer、gstbase、gstapp）
// - RTSP 流处理（rtspsrc、rtp、rtsp）
// - 视频编解码（h264、openh264、x264）
// - FFmpeg 解码器（avdec_h264 等，通过 gstlibav）
// - 音频处理（audioconvert、audioresample）
// - 录制/推流（filesink、flvmux、rtmpsink、qtdemux、mp4mux）
// - 网络/协议（tcp、udp、souphttpsrc）
// - GLib 基础库（glib、gobject、gthread、gio）
// - 常用第三方依赖（zlib、libssl、libcrypto、intl、iconv）

pub const GST_MINIMAL_DLLS: &[&str] = &[
    // ===== GLib 基础运行时 =====
    "glib-2.0-0.dll",
    "gobject-2.0-0.dll",
    "gmodule-2.0-0.dll",
    "gthread-2.0-0.dll",
    "gio-2.0-0.dll",
    "intl-8.dll",
    "iconv-2.dll",
    "ffi-7.dll",
    "pcre2-8-0.dll",
    "proxy-1.dll",
    "psl-5.dll",
    "z-1.dll",
    // ===== GStreamer 核心库 =====
    "gstreamer-1.0-0.dll",
    "gstbase-1.0-0.dll",
    "gstapp-1.0-0.dll",
    "gstaudio-1.0-0.dll",
    "gstvideo-1.0-0.dll",
    "gstpbutils-1.0-0.dll",
    "gsttag-1.0-0.dll",
    "gstriff-1.0-0.dll",
    "gstrtp-1.0-0.dll",
    "gstrtsp-1.0-0.dll",
    "gstsdp-1.0-0.dll",
    "gstnet-1.0-0.dll",
    "gstcontroller-1.0-0.dll",
    "gstfft-1.0-0.dll",
    "gstallocators-1.0-0.dll",
    "gstmpegts-1.0-0.dll",
    "gstcodecparsers-1.0-0.dll",
    "gstadaptivedemux-1.0-0.dll",
    "gstdxva-1.0-0.dll",
    "gstmse-1.0-0.dll",
    "gstd3d11-1.0-0.dll",
    "gstd3d12-1.0-0.dll",
    "gstd3dshader-1.0-0.dll",
    "gstdxva-1.0-0.dll",
    "gstmse-1.0-0.dll",
    "gstisoff-1.0-0.dll",
    "gstdxva-1.0-0.dll",
    "gstmse-1.0-0.dll",
    // ===== FFmpeg 库（gstlibav 所需） =====
    "avcodec-61.dll",
    "avfilter-10.dll",
    "avformat-61.dll",
    "avutil-59.dll",
    "swresample-5.dll",
    "swscale-8.dll",
    // ===== 常用第三方库 =====
    "libssl-3-x64.dll",
    "libcrypto-3-x64.dll",
    "libcurl.dll",
    "nghttp2.dll",
    "soup-3.0-0.dll",
    "xml2-16.dll",
    "sqlite3-0.dll",
    "json-glib-1.0-0.dll",
    "orc-0.4-0.dll",
    "orc-test-0.4-0.dll",
    "libexpat.dll",
    "fontconfig-1.dll",
    "freetype-6.dll",
    "png16.dll",
    "jpeg8.dll",
    "turbojpeg.dll",
    "bz2.dll",
    "pixman-1-0.dll",
    "cairo-2.dll",
    "cairo-gobject-2.dll",
    "harfbuzz.dll",
    "pango-1.0-0.dll",
    "pangocairo-1.0-0.dll",
    "pangoft2-1.0-0.dll",
    "pangowin32-1.0-0.dll",
    "rsvg-2-2.dll",
    "gdk_pixbuf-2.0-0.dll",
    "epoxy-0.dll",
    "graphene-1.0-0.dll",
    "gtk-4-1.dll",
    "fmt.dll",
    "accesskit-c-0.17.dll",
    "fribidi-0.dll",
    "libgcc_s_seh-1.dll",
    "libstdc++-6.dll",
    "libwinpthread-1.dll",
    // ===== 音视频编解码器 =====
    "openh264-7.dll",
    "x264-164.dll",
    "x265.dll",
    "opus-0.dll",
    "ogg-0.dll",
    "vorbis-0.dll",
    "vorbisenc-2.dll",
    "vorbisfile-3.dll",
    "theora-0.dll",
    "theoradec-1.dll",
    "theoraenc-1.dll",
    "speex-1.dll",
    "FLAC-8.dll",
    "mp3lame-0.dll",
    "libmpg123-1.dll",
    "sbc-1.dll",
    "wavpack.dll",
    "tag.dll",
    "lcevc_dec_api.dll",
    "lcevc_dec_legacy.dll",
    "lcevc_dec_pipeline_cpu.dll",
    "lcevc_dec_pipeline_legacy.dll",
    "vvdec.dll",
    "SvtAv1Enc.dll",
    "SvtJpegxs.dll",
    "dav1d.dll",
    "dca-0.dll",
    "dv-4.dll",
    "dvdnav-4.dll",
    "dvdread-8.dll",
    "ass-9.dll",
    "ltc-11.dll",
    "spandsp-0.dll",
    "srt.dll",
    "srtp2-1.dll",
    "nice-10.dll",
    "rtmp-1.dll",
    "zbar-0.dll",
    "tiff-6.dll",
    "openjp2.dll",
    "opencore-amrnb-0.dll",
    "opencore-amrwb-0.dll",
    "vo-aacenc-0.dll",
    // ===== 额外运行时（GStreamer bin 中可能需要的）=====
    "girepository-1.0-1.dll",
    "ges-1.0-0.dll",
    "gstcheck-1.0-0.dll",
    "gstcuda-1.0-0.dll",
    "gstgl-1.0-0.dll",
    "gstinsertbin-1.0-0.dll",
    "gstphotography-1.0-0.dll",
    "gstplay-1.0-0.dll",
    "gstplayer-1.0-0.dll",
    "gsttranscoder-1.0-0.dll",
    "gsturidownloader-1.0-0.dll",
    "gstvalidate-1.0-0.dll",
    "gstwebrtc-1.0-0.dll",
    "gstwebrtcnice-1.0-0.dll",
    "gstwinrt-1.0-0.dll",
    "gstrtspserver-1.0-0.dll",
    "gstsctp-1.0-0.dll",
    "gstanalytics-1.0-0.dll",
    "gstbasecamerabinsrc-1.0-0.dll",
    "gstcodecs-1.0-0.dll",
];

// 必须复制的 GStreamer 插件（按功能分组）
// 这些插件位于 lib/gstreamer-1.0/ 目录下
pub const GST_MINIMAL_PLUGINS: &[&str] = &[
    // ===== 核心与基础 =====
    "gstcoreelements.dll", // filesrc, filesink, fakesrc, fakesink, identity, queue, tee, typefind
    "gstapp.dll",          // appsrc, appsink
    // ===== RTSP / RTP =====
    "gstrtsp.dll",       // rtspsrc, rtspdec
    "gstrtp.dll",        // rtp 相关元素
    "gstrtpmanager.dll", // rtpbin, rtpsession
    // ===== 协议/网络 =====
    "gstsoup.dll", // souphttpsrc
    "gsttcp.dll",  // tcpserversrc, tcpclientsink
    "gstudp.dll",  // udpsrc, udpsink
    // ===== 容器/封装 =====
    "gstmatroska.dll", // matroskamux, matroskademux (mkv)
    "gstqtdemux.dll",  // qtdemux (mp4/mov 解封装)
    "gstisomp4.dll",   // mp4mux (mp4 封装)
    "gstflv.dll",      // flvmux, flvdemux
    "gstasf.dll",      // asfmux, asfdemux
    "gstavi.dll",      // avimux, avid emux
    // ===== 视频编解码 =====
    "gstlibav.dll",             // avdec_h264, avdec_h265, avenc_xxx (FFmpeg 桥接)
    "gstopenh264.dll",          // openh264enc, openh264dec
    "gstx264.dll",              // x264enc
    "gstvideoparsersbad.dll",   // h264parse, h265parse
    "gstvideoconvertscale.dll", // videoconvert, videoscale
    "gstvideofilter.dll",       // videobalance, gamma
    "gstvideocrop.dll",         // videocrop
    "gstvideobox.dll",          // videobox
    "gstvideorate.dll",         // videorate
    "gstvideosignal.dll",       // videosignal
    // ===== 音频编解码 =====
    "gstaudioconvert.dll",     // audioconvert
    "gstaudioresample.dll",    // audioresample
    "gstaudioparsers.dll",     // aacparse, ac3parse, mpegaudioparse
    "gstaudiomixer.dll",       // audiomixer
    "gstaudiolatency.dll",     // audiolatency
    "gstaudiofx.dll",          // audiofx (equalizer, compressor 等)
    "gstaudiofxbad.dll",       // audiofxbad
    "gstaudiobuffersplit.dll", // audiobuffersplit
    "gstaudiotestsrc.dll",     // audiotestsrc
    "gstaudiorate.dll",        // audiorate
    "gstvolume.dll",           // volume
    // ===== 音频编码器 =====
    "gstlamemp3.dll",  // lamemp3enc
    "gstfaac.dll",     // faac
    "gstvoaacenc.dll", // voaacenc
    "gstvorbis.dll",   // vorbisenc, vorbisdec
    "gstopus.dll",     // opusenc, opusdec
    "gstflac.dll",     // flacenc, flacdec
    "gstspeex.dll",    // speexenc, speexdec
    "gstlame.dll",     // lame
    // ===== 录制/推流相关 =====
    "gstmultipart.dll", // multipartmux (MJPEG 流)
    "gstjpeg.dll",      // jpegenc, jpegdec
    "gstpng.dll",       // pngenc, pngdec
    // ===== 字幕/文本 =====
    "gstsubparse.dll",  // subparse
    "gstassrender.dll", // assrender
    // ===== 其他常用 =====
    "gsttypefindfunctions.dll",  // 类型发现
    "gstplayback.dll",           // playbin, playbin3, uridecodebin
    "gstdecodebin.dll",          // decodebin
    "gstencoding.dll",           // encodebin
    "gstcompositor.dll",         // compositor (视频合成)
    "gstinterleave.dll",         // interleave, deinterleave
    "gstlevel.dll",              // level
    "gstdebug.dll",              // debug 元素
    "gsteffectv.dll",            // effectv (视频特效)
    "gstequalizer.dll",          // equalizer
    "gstnavigationtest.dll",     // navigationtest
    "gstoverlaycomposition.dll", // overlaycomposition
    "gstpango.dll",              // textoverlay, clockoverlay
    "gstsegmentclip.dll",        // segmentclip
    "gstshapewipe.dll",          // shapewipe
    "gstsmpte.dll",              // smpte
    "gstspectrum.dll",           // spectrum
    "gstvideoconvert.dll",       // videoconvert (旧版)
    "gstvideofiltersbad.dll",    // videofiltersbad
    "gstvideomixer.dll",         // videomixer
    "gstwinks.dll",              // winks (Windows 摄像头)
    "gstwinscreencap.dll",       // winscreencap (Windows 屏幕捕获)
    "gstd3d11.dll",              // d3d11 元素
    "gstd3d12.dll",              // d3d12 元素
    "gstd3dvideosink.dll",       // d3dvideosink
    "gstwasapi.dll",             // wasapi (Windows 音频)
    "gstdirectsoundsrc.dll",     // directsoundsrc
    "gstdirectsoundsink.dll",    // directsoundsink
    "gstwaveformsink.dll",       // waveformsink
];
