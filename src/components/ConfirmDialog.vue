<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useVoice } from '../composables/useVoice'
const { confirmation, answerConfirmation } = useVoice()
const dialog = ref<HTMLDialogElement | null>(null)
onMounted(() => dialog.value?.showModal())
</script>
<template>
  <dialog ref="dialog" class="confirm-dialog" aria-labelledby="confirm-title" aria-describedby="confirm-text" @cancel.prevent="answerConfirmation(false)">
    <div class="dialog-content"><span class="eyebrow">请确认操作</span><h2 id="confirm-title">{{ confirmation?.title }}</h2><p id="confirm-text" class="muted">{{ confirmation?.text }}</p><div class="actions end"><button autofocus @click="answerConfirmation(false)">取消</button><button class="danger" @click="answerConfirmation(true)">{{ confirmation?.action }}</button></div></div>
  </dialog>
</template>
