create table clip (
    clip_key text not null constraint clip_pk primary key,
    persona text not null,
    spoken_text text not null
)
;

create table clip_recording (
    clip_key text not null constraint clip_recording_clip_fk references clip (clip_key),
    engine_code text not null,
    audio_sha256 text not null,
    audio_size_bytes integer not null,
    constraint clip_recording_pk primary key (clip_key, engine_code)
)
;

-- Readers built before clip_recording existed read only this view, and fail on an engine code they do not know.
create view clip_audio as
select
    clip_key,
    engine_code,
    audio_sha256,
    audio_size_bytes
from clip_recording
where engine_code in ('kokoro', 'macos_say')
;
